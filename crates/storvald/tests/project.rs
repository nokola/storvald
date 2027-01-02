//! A project's page, run with no window: the tree of the project's
//! folders and files at its left.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use storvald::file_page::FilePage;
use storvald::pane_kind::project_and_path;
use storvald::preview_page::PreviewPage;
use storvald::project_files::{FileRow, project_rows};
use storvald::project_page::ProjectPage;
use storvald::settings::PreviewLook;
use storvald::side_rows::{List, RowKey};
use storvald::skills::Skill;
use storvald::ui::{file_page, home_page, preview_page, project_page};
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use turbodot::gogo::page::ScreenClass;
use turbodot::gogo::{Buttons, ClipText, Draw, Key, Kind, Mods, NodeId, NodeName, Phase, PointEpx, PropKey, RectEpx, SizeEpx, Value};
use turbodot::prelude::{Epx, Host, ItemKey, PageUi};
use turbodot::{Buf_Straight_Srgb_4xU8_RGBA, FileOnlyPage, FilesAsk, FixedDeviceFacts, Gpu, Picture, PlatformAsk, Program};

use crate::place::own_folder::own_folder;
use crate::place::{home_tab, project_tab, shown_box};

/// Nodes of Home.
const HOME: home_page::Names = home_page::NAMES;
/// Nodes of a project's page.
const PROJECT: project_page::Names = project_page::NAMES;
/// The names of the tree's page, in the pane "Project" of a project's page.
const TREE: storvald::ui::project_tree_page::Names = storvald::ui::project_tree_page::NAMES;
/// Nodes of an open file's page.
const FILE: file_page::Names = file_page::NAMES;
/// Nodes of a `.gogo` file's preview.
const PREVIEW: preview_page::Names = preview_page::NAMES;

/// The window size of every test frame: as tall as the window the app
/// opens at, and wide enough that every tool of a preview fits in its
/// toolbar.
///
/// Needed because at the width the app opens at, a preview's tools wait in
/// the list behind its "…" button, so a test pressing one would press
/// whatever is under the tool's empty place. The narrow toolbar has its own
/// test.
const TEST_WINDOW_EPX: SizeEpx = SizeEpx::new(2400.0, WINDOW_SIZE_EPX.h.0);

/// For a test of what the first frame has in it (`Start::longest_wait`): long
/// enough for a machine busy with every other test.
const LONG_WAIT: Option<Duration> = Some(Duration::from_secs(60));

/// One frame at `TEST_WINDOW_EPX`, `dt` seconds after last.
fn frame(program: &mut Program<AppState>, dt: f32) -> bool {
    program.frame(TEST_WINDOW_EPX, dt)
}

/// A folder of one test's own in the system's temporary folder, with a
/// project in it: folders `src` (one file), `docs` (two) and `.git`
/// (one), and two files beside them.
fn project(name: &str) -> PathBuf {
    let folder: PathBuf = own_folder(&format!("project_{name}")).join("Moon Lander");
    for (file, text) in [("src/main.rs", "fn main() {}"), ("docs/plan.md", "# Plan"), ("docs/Art.md", "# Art"), (".git/config", ""), ("readme.md", "# Moon Lander"), ("Cargo.toml", "[package]")] {
        let path: PathBuf = folder.join(file);
        std::fs::create_dir_all(path.parent().expect("a file lies in a folder")).expect("the folder can be made");
        std::fs::write(&path, text).expect("the file can be written");
    }
    folder
}

/// The page under the strip of tabs.
fn content(program: &Program<AppState>) -> &PageUi {
    program.child_page_ui(shown_box(program)).expect("a page under the tabs")
}

/// The tree's page, in the pane "Project" of the project's page under the
/// tabs: its rows, its words, what is open and picked in it.
fn tree_ui(program: &Program<AppState>) -> &PageUi {
    program.child_page_ui_in(&[shown_box(program), PROJECT.tree.node()]).expect("the tree's page in the pane \"Project\"")
}

/// The open file that shows, by its path, with what its pane says of it.
/// `None`: none is open.
fn shown_file(program: &Program<AppState>) -> Option<(String, String)> {
    let ui: &PageUi = content(program);
    let pane: NodeId = ui.rows(PROJECT.open_files).into_iter().find(|pane| ui.layout().expect("laid out").rect(*pane).w > Epx::ZERO)?;
    let names = PROJECT.open_files.at(pane);
    Some((ui.text_of(names.file_path)?.to_string(), ui.text_of(names.file_items)?.to_string()))
}

/// The path of the open file that shows.
fn shown_path(program: &Program<AppState>) -> Option<String> {
    shown_file(program).map(|(path, _)| path)
}

/// Press and lift at `at`, then a frame.
fn tap_at(program: &mut Program<AppState>, at: PointEpx, t: f64) {
    program.touch(Phase::Down, at, t);
    program.touch(Phase::Up, at, t + 0.05);
    frame(program, 1.0 / 60.0);
}

/// The program with the project in `folder` open, its page under the
/// tabs: Home's "Open Existing" button, and the folder dialog answered
/// as the device would.
fn opened(folder: &Path) -> Program<AppState> {
    opened_with(folder, Start::default())
}

/// As `opened`, with a program that starts as `start` says.
fn opened_with(folder: &Path, start: Start) -> Program<AppState> {
    let mut program: Program<AppState> = storvald::program(start).expect("the pages can be shown");
    frame(&mut program, 0.0);
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    let at: PointEpx = content(&program).layout().expect("laid out").rect(HOME.open_existing).center();
    tap_at(&mut program, at, 1.0);
    assert!(matches!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { .. })), "the button asks for a folder");
    assert!(program.folder_picked(Some(folder.to_path_buf())), "Home waits for the folder");
    frame(&mut program, 1.0 / 60.0);
    frame(&mut program, 1.0 / 60.0);
    assert!(program.child_page::<ProjectPage>(shown_box(&program)).is_some(), "the project's page shows under the tabs");
    read_to_the_end(&mut program);
    program
}

/// Frames until the project's page has read all of its project: the read
/// runs on a thread.
fn read_to_the_end(program: &mut Program<AppState>) {
    let started: std::time::Instant = std::time::Instant::now();
    while program.child_page::<ProjectPage>(shown_box(program)).is_some_and(|page| page.is_reading()) {
        assert!(started.elapsed() < std::time::Duration::from_secs(120), "the read ends");
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame(program, 1.0 / 60.0);
    }
}

/// The key the side pane's tree has for the file or folder at `path` in
/// Files.
fn file_key(path: &str) -> ItemKey {
    ItemKey::from(&RowKey::File(path.to_string()))
}

/// The row of the side pane with the key `key` and its place in the window.
fn side_row(program: &Program<AppState>, key: &RowKey) -> (NodeId, RectEpx) {
    let ui: &PageUi = tree_ui(program);
    let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).unwrap_or_else(|| panic!("no row for `{key:?}`"));
    (row, ui.layout().expect("laid out").rect(row))
}

/// The row of `path` in Files and its place in the window.
fn row_of(program: &Program<AppState>, path: &str) -> (NodeId, RectEpx) {
    side_row(program, &RowKey::File(path.to_string()))
}

/// The keys of the side pane's rows that show, top to bottom: a row folded
/// away has no height.
fn shown_rows(program: &Program<AppState>) -> Vec<RowKey> {
    let ui: &PageUi = tree_ui(program);
    let mut shown: Vec<(f32, RowKey)> = Vec::new();
    for row in ui.rows(TREE.rows) {
        let rect: RectEpx = ui.layout().expect("laid out").rect(row);
        if let (true, Some(key)) = (rect.h > Epx(0.0), ui.row_key(row)) {
            shown.push((rect.y.0, RowKey::of(key).unwrap_or_else(|| panic!("a key of the side pane: {key:?}"))));
        }
    }
    shown.sort_by(|a, b| a.0.total_cmp(&b.0));
    shown.into_iter().map(|(_, key)| key).collect()
}

/// The paths of the rows of Files that show, top to bottom.
fn shown_files(program: &Program<AppState>) -> Vec<String> {
    shown_rows(program).into_iter().filter_map(|key| if let RowKey::File(path) = key { Some(path) } else { None }).collect()
}

/// Press and lift near the right end of the side pane's row `key`.
fn tap_row(program: &mut Program<AppState>, key: &RowKey, t: f64) {
    let rect: RectEpx = side_row(program, key).1;
    tap_at(program, PointEpx { x: rect.x + rect.w - Epx(12.0), y: rect.y + rect.h / 2.0 }, t);
}

/// Press and lift near the right end of the row of `path` in Files.
fn tap_file(program: &mut Program<AppState>, path: &str, t: f64) {
    tap_row(program, &RowKey::File(path.to_string()), t);
}

/// Where `node` of the page `ui` is in the window.
fn rect(ui: &PageUi, node: impl NodeName) -> RectEpx {
    ui.layout().expect("laid out").rect(node)
}

/// Two presses in a row on the tree's row for `path`.
fn double_tap_file(program: &mut Program<AppState>, path: &str, t: f64) {
    tap_file(program, path, t);
    tap_file(program, path, t + 0.2);
}

/// A double click of the mouse on the tree's row for `path`, as a calm hand
/// makes it: the presses `apart` seconds apart, at one place of the window.
fn double_click_file(program: &mut Program<AppState>, path: &str, t: f64, apart: f64) {
    let rect: RectEpx = row_of(program, path).1;
    let at: PointEpx = PointEpx { x: rect.x + Epx(80.0), y: rect.center().y };
    for t in [t, t + apart] {
        program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::NONE);
        frame(program, 1.0 / 60.0);
        program.mouse_button(Buttons::PRIMARY, false, at, t + 0.08, Mods::NONE);
        for _ in 0..8 {
            frame(program, 1.0 / 60.0);
        }
    }
}

/// Calls `call` with the page of the open file at `path`.
fn in_file<R>(program: &mut Program<AppState>, path: &str, call: impl FnOnce(&mut FilePage, &mut Host<'_, AppState>) -> R) -> R {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).unwrap_or_else(|| panic!("no pane for `{path}`"));
    let mut answer: Option<R> = None;
    program.with_child_page::<ProjectPage>(shown_box(program), |_, host| {
        host.with_child_page(PROJECT.open_files.at(pane).content, |file: &mut FilePage, host| answer = Some(call(file, host)));
    });
    answer.unwrap_or_else(|| panic!("no page for `{path}`"))
}

/// Whether the pane of the open file at `path` has the file's page.
fn has_page(program: &mut Program<AppState>, path: &str) -> bool {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("its pane");
    let mut has: bool = false;
    program.with_child_page::<ProjectPage>(shown_box(program), |_, host| has = host.with_child_page(PROJECT.open_files.at(pane).content, |_: &mut FilePage, _| {}));
    has
}

/// Frames until the page of the open file at `path` has read it.
fn read_file_to_the_end(program: &mut Program<AppState>, path: &str) {
    let started: std::time::Instant = std::time::Instant::now();
    while in_file(program, path, |file, _| file.is_reading()) {
        assert!(started.elapsed() < std::time::Duration::from_secs(120), "the read ends");
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame(program, 1.0 / 60.0);
    }
    frame(program, 1.0 / 60.0);
}

/// The box that shows in the page of the open file at `path`, by its name,
/// with its words (a picture has none).
fn file_shows(program: &mut Program<AppState>, path: &str) -> (&'static str, String) {
    read_file_to_the_end(program, path);
    in_file(program, path, |_, host| {
        let layout = host.ui.layout().expect("laid out");
        let shown: Vec<(&'static str, String)> = [
            ("markdown", FILE.markdown.node(), host.ui.source_of(FILE.markdown)),
            ("code", FILE.code.node(), host.ui.source_of(FILE.code)),
            ("picture", FILE.picture.node(), None),
            ("note", FILE.note.node(), host.ui.text_of(FILE.note.node())),
        ]
        .into_iter()
        .filter(|(_, node, _)| layout.rect(*node).h > Epx::ZERO)
        .map(|(name, _, words)| (name, words.unwrap_or_default().to_string()))
        .collect();
        assert_eq!(shown.len(), 1, "one box shows: {shown:?}");
        shown[0].clone()
    })
}

/// A project's page lists what lies in the project's folder: folders
/// first, each list by name with no notice of capitals, and git's own
/// folder left out. No folder is open, so no file inside one is read.
///
/// Red when the page hands its tree no rows, in another order, or the
/// rows of a folder nobody opened.
#[test]
fn a_project_lists_its_folders_then_its_files() {
    let folder: PathBuf = project("lists");
    let program: Program<AppState> = opened(&folder);
    assert_eq!(shown_files(&program), ["docs", "src", "Cargo.toml", "readme.md"]);
    let rows: Vec<FileRow> = program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page").rows().to_vec();
    assert_eq!(rows.len(), 4, "a closed folder's files are not read: {rows:?}");
    assert!(rows.iter().all(|row| row.level == 0));
    assert_eq!(rows.iter().filter(|row| row.is_file).count(), 2);
}

/// A tap on a folder opens it and shows what lies in it under it, one
/// level in; a second tap folds those rows away. What lies in a folder
/// is read when it opens: a file written after the page was shown is
/// there.
///
/// Red when a folder's files are read once at the page's start, when an
/// opened folder shows nothing, or when its rows are not moved in.
#[test]
fn a_folder_is_read_from_the_disk_when_it_opens() {
    let folder: PathBuf = project("opens");
    let mut program: Program<AppState> = opened(&folder);
    std::fs::write(folder.join("docs/later.md"), "# Later").expect("the file can be written");
    tap_file(&mut program, "docs", 2.0);
    assert_eq!(shown_files(&program), ["docs", "docs/Art.md", "docs/later.md", "docs/plan.md", "src", "Cargo.toml", "readme.md"]);
    let rows: Vec<FileRow> = program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page").rows().to_vec();
    assert_eq!(rows.iter().find(|row| row.path == "docs/plan.md").map(|row| (row.level, row.is_file, row.name.as_str())), Some((1, true, "plan.md")), "a folder's file sits one level in");
    tap_file(&mut program, "docs", 3.0);
    assert_eq!(shown_files(&program), ["docs", "src", "Cargo.toml", "readme.md"]);
    // Opened again, with a folder in it open too: both are read.
    std::fs::create_dir_all(folder.join("docs/old")).expect("the folder can be made");
    std::fs::write(folder.join("docs/old/first.md"), "# First").expect("the file can be written");
    tap_file(&mut program, "docs", 4.0);
    tap_file(&mut program, "docs/old", 5.0);
    assert_eq!(shown_files(&program), ["docs", "docs/old", "docs/old/first.md", "docs/Art.md", "docs/later.md", "docs/plan.md", "src", "Cargo.toml", "readme.md"]);
    assert_eq!(project_rows(&folder, &|path: &str| path == "docs").len(), 8, "the same rows, read with no page: `docs/old` closed");
}

/// A press on a file opens it in a pane of its own beside the tree, and
/// selects its row; a press on a folder opens none. A file that is open
/// gets no second pane, and a pane that closes shows the one before it.
///
/// Red when a file's press does not reach the page with its path.
#[test]
fn a_press_on_a_file_opens_it() {
    let folder: PathBuf = project("press");
    let mut program: Program<AppState> = opened(&folder);
    assert_eq!(shown_path(&program), None);
    tap_file(&mut program, "src", 2.0);
    assert_eq!(shown_path(&program), None, "a folder is no file");
    double_tap_file(&mut program, "src/main.rs", 3.0);
    assert_eq!(shown_path(&program), Some("src/main.rs".to_string()));
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [file_key("src/main.rs")]);
    tap_file(&mut program, "readme.md", 4.0);
    tap_file(&mut program, "src/main.rs", 5.0);
    assert_eq!(shown_path(&program), Some("src/main.rs".to_string()));
    assert_eq!(content(&program).rows(PROJECT.open_files).len(), 2);
    // The tree is the group in use, and never closes: the key goes to the
    // file's group once the file is pressed.
    let pane: RectEpx = content(&program).layout().expect("laid out").rect(content(&program).rows(PROJECT.open_files)[0]);
    tap_at(&mut program, pane.center(), 6.0);
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(shown_path(&program), Some("readme.md".to_string()));
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(shown_path(&program), None);
    assert!(program.child_page::<ProjectPage>(shown_box(&program)).is_some(), "the project stays open");
}

/// The keyboard walks the tree: Right opens the folder under the
/// cursor, which reads it, Down goes to its first file, and Enter
/// presses that file.
///
/// Red when a folder opened by a key is not read, or a key's press
/// does not reach the page.
#[test]
fn the_keyboard_opens_a_folder_and_presses_a_file() {
    let folder: PathBuf = project("keys");
    let mut program: Program<AppState> = opened(&folder);
    // A tap puts the keyboard's cursor on `src` (and opens it); Left
    // closes it again.
    tap_file(&mut program, "src", 2.0);
    program.key(Key::Left, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(shown_files(&program), ["docs", "src", "Cargo.toml", "readme.md"]);
    program.key(Key::Right, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(shown_files(&program), ["docs", "src", "src/main.rs", "Cargo.toml", "readme.md"]);
    program.key(Key::Down, Mods::NONE);
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(shown_path(&program), Some("src/main.rs".to_string()));
}

/// A row takes the mouse from the window's left edge on, however deep
/// the file sits: the tree has no margin, and the room a level moves
/// the name in by is the row's.
///
/// Red when the tree's side keeps a padding around the tree.
#[test]
fn a_row_takes_a_press_at_the_windows_left_edge() {
    let folder: PathBuf = project("edge");
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "src", 2.0);
    let row: RectEpx = row_of(&program, "src/main.rs").1;
    assert_eq!(row.x, Epx(0.0));
    tap_at(&mut program, PointEpx { x: Epx(1.0), y: row.y + row.h / 2.0 }, 3.0);
    assert_eq!(shown_path(&program), Some("src/main.rs".to_string()));
}

/// The mouse drags the tree's scroll bar, through the window's page and the
/// project's page in it: to the end and back, and no row is pressed.
#[test]
fn the_trees_scroll_bar_is_dragged() {
    let folder: PathBuf = project("bar");
    std::fs::create_dir(folder.join("src/many")).expect("a folder in the test's own folder");
    for number in 0..200 {
        std::fs::write(folder.join(format!("src/many/{number:03}.rs")), "").expect("a file in the test's own folder");
    }
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "src", 2.0);
    tap_file(&mut program, "src/many", 3.0);
    let tree: RectEpx = tree_ui(&program).layout().expect("laid out").rect(TREE.lists);
    assert_eq!(row_of(&program, "src").1.w, tree.w, "the bar takes no room from the rows");
    let at = |y: Epx| PointEpx { x: tree.right() - Epx(5.0), y };
    program.mouse_moved(at(tree.y + Epx(5.0)), 4.0, Mods::NONE);
    program.mouse_button(Buttons::PRIMARY, true, at(tree.y + Epx(5.0)), 4.1, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert!(shown_files(&program).last().is_some_and(|last| last.ends_with(".rs")), "more rows than fit");
    for (y, first_or_last) in [(tree.bottom() + Epx(100.0), "readme.md"), (tree.y - Epx(100.0), "docs")] {
        program.mouse_moved(at(y), 4.2, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
        let files: Vec<String> = shown_files(&program);
        assert!([files.first(), files.last()].contains(&Some(&first_or_last.to_string())), "{files:?}");
    }
    program.mouse_button(Buttons::PRIMARY, false, at(tree.y), 4.3, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [file_key("src/many")], "the row pressed before");
}

/// A folder of many files opens with a row for each file in view and no
/// more, and the End key goes to its last file.
///
/// Red when the tree makes a row for every file of the folder.
#[test]
fn a_folder_of_many_files_makes_the_rows_in_view() {
    let folder: PathBuf = project("many");
    let mut program: Program<AppState> = opened(&folder);
    std::fs::create_dir(folder.join("src/many")).expect("a folder in the test's own folder");
    for number in 0..600 {
        std::fs::write(folder.join(format!("src/many/{number:03}.rs")), "").expect("a file in the test's own folder");
    }
    tap_file(&mut program, "src", 2.0);
    tap_file(&mut program, "src/many", 3.0);
    assert_eq!(program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page").rows().len(), 606, "every file is in the tree's items");
    assert!(tree_ui(&program).rows(TREE.rows).len() < 60, "{} rows", tree_ui(&program).rows(TREE.rows).len());
    let at_end: String = {
        program.key(Key::End, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
        shown_files(&program).pop().expect("a last row")
    };
    assert_eq!(at_end, "readme.md");
}

/// Writes `text` into `file` of the project in `folder` and tells the
/// program, as the loop does when the OS says it, then draws until the
/// bars rest.
fn save(program: &mut Program<AppState>, folder: &Path, file: &str, text: &str) {
    let path: PathBuf = folder.join(file);
    std::fs::write(&path, text).expect("the file can be written");
    assert!(program.files_changed(&[path]), "the project's page asked to hear of its folder");
    rest(program);
}

/// Frames until a bar that moves has come to rest.
fn rest(program: &mut Program<AppState>) {
    read_to_the_end(program);
    for _ in 0..30 {
        frame(program, 1.0 / 60.0);
    }
}

/// What the row of `path` in Files says (`side_row_says`).
fn row_says(program: &Program<AppState>, path: &str) -> (Vec<String>, Option<u32>) {
    side_row_says(program, &RowKey::File(path.to_string()))
}

/// The words in the side pane's row `key` that show, left to right and down,
/// and how long its bar is of the bar's room, in percent (`None`: no bar).
fn side_row_says(program: &Program<AppState>, key: &RowKey) -> (Vec<String>, Option<u32>) {
    let ui: &PageUi = tree_ui(program);
    let (row, _) = side_row(program, key);
    let page = &ui.page;
    let mut words: Vec<(f32, f32, String)> = Vec::new();
    let mut bar: Vec<f32> = Vec::new();
    for node in page.descendants(row) {
        let rect: RectEpx = ui.layout().expect("laid out").rect(node);
        if rect.h <= Epx(0.0) {
            continue;
        }
        match page.nodes[node.index()].kind {
            Kind::Label if ui.text_of(node).is_none_or(str::is_empty) => {}
            Kind::Label => words.push((rect.y.0, rect.x.0, ui.text_of(node).unwrap_or("").to_string())),
            _ if rect.h == Epx(3.0) => bar.push(rect.w.0),
            _ => {}
        }
    }
    words.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
    bar.sort_by(f32::total_cmp);
    let percent: Option<u32> = bar.last().map(|room| (bar[0] * 100.0 / room).round() as u32);
    (words.into_iter().map(|(_, _, word)| word).collect(), percent)
}

/// A `.md` file with items that have a status shows how much of them is
/// completed and what is left, on a taller row with a bar; one with none
/// is a row like any file. Saving the file shows its new counts, with
/// nothing pressed, and pressing it lists every status at the right.
///
/// Red when the page counts once, at its start, or asks to hear of no
/// folder.
#[test]
fn a_tracker_shows_how_much_is_done_as_it_is_saved() {
    let folder: PathBuf = project("tracker");
    std::fs::write(folder.join("todo.md"), "- DONE the base\n- TODO the roof\n- LATER a garden\n- CUT a tower\n").expect("the file can be written");
    let mut program: Program<AppState> = opened(&folder);
    assert_eq!(program.take_files_ask(), Some(FilesAsk::Watch(folder.clone())));
    rest(&mut program);
    assert_eq!(row_says(&program, "todo.md"), (vec!["todo.md".to_string(), "50%".to_string(), "2 of 4 · 1 todo · 1 later".to_string()], Some(50)));
    assert_eq!(row_says(&program, "readme.md"), (vec!["readme.md".to_string()], None), "a file that tracks nothing");
    assert_eq!((row_of(&program, "todo.md").1.h, row_of(&program, "readme.md").1.h), (Epx(48.0), Epx(25.0)));

    tap_file(&mut program, "todo.md", 2.0);
    assert_eq!(shown_file(&program), Some(("todo.md".to_string(), "50%: 2 of 4 · 1 todo · 1 later · 1 done · 1 cut".to_string())));
    let ui: &PageUi = content(&program);
    let pane: NodeId = ui.row_for_key(PROJECT.panes, &ItemKey::from("todo.md")).expect("its pane");
    let names = PROJECT.open_files.at(pane);
    assert_eq!(rect(ui, names.file_items).y, rect(ui, names.file_path).y, "the path and the items, one size, stand on one line");
    save(&mut program, &folder, "todo.md", "- DONE the base\n- DONE the roof\n- LATER a garden\n- CUT a tower\n");
    assert_eq!(row_says(&program, "todo.md"), (vec!["todo.md".to_string(), "75%".to_string(), "3 of 4 · 1 later".to_string()], Some(75)));
    assert_eq!(shown_file(&program), Some(("todo.md".to_string(), "75%: 3 of 4 · 1 later · 2 done · 1 cut".to_string())));
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [file_key("todo.md")], "the picked file stays picked");

    // A todo file with no item in it becomes a tracker, and back.
    save(&mut program, &folder, "todo-later.md", "# Later\n");
    assert_eq!(row_says(&program, "todo-later.md").1, None);
    save(&mut program, &folder, "todo-later.md", "# Later\n- [x] lands\n- [ ] flies back\n");
    assert_eq!(row_says(&program, "todo-later.md").1, Some(50));
    save(&mut program, &folder, "todo-later.md", "# Later\n");
    assert_eq!((row_says(&program, "todo-later.md").1, row_of(&program, "todo-later.md").1.h), (None, Epx(25.0)));

    // Only `todo*.md` is counted, whatever another file holds.
    save(&mut program, &folder, "readme.md", "# Moon Lander\n- [x] lands\n- [ ] flies back\n");
    assert_eq!((row_says(&program, "readme.md").1, row_of(&program, "readme.md").1.h), (None, Epx(25.0)));
}

/// A file made, renamed or deleted comes and goes in the tree, where its
/// folder is open; the open folders and the picked file stay. What
/// changes in a closed folder is read when it opens.
#[test]
fn the_tree_follows_the_disk() {
    let folder: PathBuf = project("follows");
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "docs", 2.0);
    tap_file(&mut program, "docs/plan.md", 3.0);
    let tell = |program: &mut Program<AppState>, files: &[&str]| {
        program.files_changed(&files.iter().map(|file| folder.join(file)).collect::<Vec<_>>());
        rest(program);
    };
    std::fs::write(folder.join("docs/todo-new.md"), "- TODO it\n").expect("the file can be written");
    std::fs::remove_file(folder.join("Cargo.toml")).expect("the file can be deleted");
    std::fs::write(folder.join("src/unseen.rs"), "").expect("the file can be written");
    tell(&mut program, &["docs", "docs/todo-new.md", "Cargo.toml", "src/unseen.rs", ".git/index"]);
    assert_eq!(shown_files(&program), ["docs", "docs/Art.md", "docs/plan.md", "docs/todo-new.md", "src", "readme.md"]);
    assert_eq!(row_says(&program, "docs/todo-new.md").1, Some(0));
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [file_key("docs/plan.md")]);
    std::fs::rename(folder.join("docs/todo-new.md"), folder.join("docs/todo-old.md")).expect("the file can be renamed");
    tell(&mut program, &["docs/todo-new.md", "docs/todo-old.md"]);
    assert_eq!(shown_files(&program), ["docs", "docs/Art.md", "docs/plan.md", "docs/todo-old.md", "src", "readme.md"]);
    tap_file(&mut program, "src", 4.0);
    assert!(shown_files(&program).contains(&"src/unseen.rs".to_string()));
    // The OS lost count: everything is looked at again.
    std::fs::write(folder.join("docs/todo-old.md"), "- DONE it\n").expect("the file can be written");
    std::fs::write(folder.join("last.txt"), "").expect("the file can be written");
    tell(&mut program, &[""]);
    assert!(shown_files(&program).contains(&"last.txt".to_string()));
    assert_eq!(row_says(&program, "docs/todo-old.md").1, Some(100));
}

/// Writes `text` into `file` in `folder`, whose folders are made.
fn write(folder: &Path, file: &str, text: &str) {
    let path: PathBuf = folder.join(file);
    std::fs::create_dir_all(path.parent().expect("a file lies in a folder")).expect("the folder can be made");
    std::fs::write(path, text).expect("the file can be written");
}

/// What the side pane's rows that show say, top to bottom, two spaces a
/// level, with what stands at their right.
fn side_pane(program: &Program<AppState>) -> Vec<String> {
    let page: &ProjectPage = program.child_page::<ProjectPage>(shown_box(program)).expect("the project's page");
    shown_rows(program)
        .into_iter()
        .map(|key| {
            let level: u16 = page.side_rows().iter().find(|row| row.key == key).expect("a row of the page").level;
            format!("{}{}", "  ".repeat(usize::from(level)), side_row_says(program, &key).0.join(" | "))
        })
        .collect()
}

/// The side pane opens on Files, with Todos and "Skills & rules" closed
/// over it. Todos has every todo file of the project, by name, with its
/// bar, and those with nothing left to do in "Done", whatever they are named;
/// a press opens one, as a press on its row in Files does, and the row pressed
/// stays the picked one. The list follows the disk.
///
/// Red when a list is missing, a todo file's row in one list does not
/// follow a save that its row in the other does, a file that is done stays
/// among the others or one with work again stays in "Done", or a press on it
/// opens nothing.
#[test]
fn todos_lists_every_todo_file() {
    let folder: PathBuf = project("todos");
    write(&folder, "docs/todo-tree.md", "- DONE a\n- TODO b\n");
    write(&folder, "docs/todo-menu.md", "- DONE a\n");
    write(&folder, "todo-main.md", "- TODO a\n");
    write(&folder, "target/todo-other.md", "- TODO another's\n");
    write(&folder, ".gitignore", "target/\n");
    let mut program: Program<AppState> = opened(&folder);
    assert_eq!(side_pane(&program)[..4], ["Todos | 50%", "Skills & rules", "Files", "  docs | 66%"]);
    tap_row(&mut program, &RowKey::List(List::Todos), 2.0);
    rest(&mut program);
    let of_todos = |program: &Program<AppState>| -> Vec<String> { side_pane(program).into_iter().take_while(|line| line != "Skills & rules").collect() };
    assert_eq!(of_todos(&program), ["Todos | 50%", "  todo-main.md | 0% | 0 of 1 · 1 todo", "  todo-tree.md | 50% | 1 of 2 · 1 todo", "  Done | 1"]);
    let tree: RowKey = RowKey::Todo("docs/todo-tree.md".to_string());
    assert_eq!((side_row(&program, &tree).1.h, side_row_says(&program, &tree).1), (Epx(48.0), Some(50)), "a tracker's row, with its bar");

    tap_row(&mut program, &tree, 3.0);
    assert_eq!(shown_path(&program), Some("docs/todo-tree.md".to_string()));
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&tree)]);
    tap_file(&mut program, "docs", 4.0);
    save(&mut program, &folder, "docs/todo-tree.md", "- DONE a\n- DONE b\n");
    assert_eq!(of_todos(&program), ["Todos | 75%", "  todo-main.md | 0% | 0 of 1 · 1 todo", "  Done | 2"], "nothing left in it");
    tap_row(&mut program, &RowKey::Group("todos/done".to_string()), 5.0);
    rest(&mut program);
    assert_eq!((side_row_says(&program, &tree).1, row_says(&program, "docs/todo-tree.md").1), (Some(100), Some(100)), "both its rows");
    tap_row(&mut program, &tree, 5.5);
    save(&mut program, &folder, "docs/todo-tree.md", "- DONE a\n- LATER b\n");
    assert_eq!(of_todos(&program), ["Todos | 50%", "  todo-main.md | 0% | 0 of 1 · 1 todo", "  todo-tree.md | 50% | 1 of 2 · 1 later", "  Done | 1", "    todo-menu.md | 100% | 1 of 1"], "work again");
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&tree)], "still the picked one");

    write(&folder, "web/todo-main.md", "- DONE a\n");
    assert!(program.files_changed(&[folder.join("web")]));
    rest(&mut program);
    std::fs::remove_file(folder.join("docs/todo-tree.md")).expect("the file can be deleted");
    assert!(program.files_changed(&[folder.join("docs/todo-tree.md")]));
    rest(&mut program);
    assert_eq!(of_todos(&program), ["Todos | 66%", "  todo-main.md | 0% | 0 of 1 · 1 todo", "  Done | 2", "    web/todo-main.md | 100% | 1 of 1", "    todo-menu.md | 100% | 1 of 1"], "two of one name say where they lie");
}

/// Which todo files have nothing left to do is kept for the next start: each
/// has its row under "Done", or over it, in the first frame, also when there
/// are more of them than that frame waits for.
///
/// Red when a file that is done stands among the others until it is counted,
/// and its row then leaves from under the pointer.
#[test]
fn what_is_done_is_known_in_the_first_frame() {
    let folder: PathBuf = project("todos_done");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let _ = std::fs::remove_dir_all(&data);
    write(&folder, "todo-left.md", "- TODO a\n");
    let long: String = "- DONE a\n".repeat(2000);
    for at in 0..300 {
        write(&folder, &format!("docs/todo-{at:03}.md"), &long);
    }
    let start = || Start { data_folder: Some(data.clone()), ..Start::default() };
    let mut program: Program<AppState> = opened_with(&folder, start());
    tap_row(&mut program, &RowKey::List(List::Todos), 2.0);
    rest(&mut program);
    let rows = |program: &Program<AppState>| -> Vec<String> { side_pane(program).into_iter().skip(1).take(2).collect() };
    assert_eq!(rows(&program), ["  todo-left.md | 0% | 0 of 1 · 1 todo", "  Done | 300"]);
    program.quitting();
    let mut again: Program<AppState> = storvald::program(start()).expect("the pages can be shown");
    frame(&mut again, 0.0);
    assert_eq!(rows(&again)[1], "  Done | 300");
}

/// A list that was left open has its rows in the first frame of the next
/// start, its todo files' bars too, before the project is looked through:
/// nothing under it moves.
#[test]
fn a_list_left_open_is_there_in_the_first_frame() {
    let folder: PathBuf = project("todos_left");
    let home: PathBuf = folder.parent().expect("a folder of the test's own").join("home");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    for old in [&home, &data] {
        let _ = std::fs::remove_dir_all(old);
    }
    write(&folder, "docs/todo-tree.md", "- DONE a\n- TODO b\n");
    write(&folder, "docs/todo-menu.md", "- DONE a\n");
    write(&folder, ".claude/rules/ai/levels.md", "# Levels");
    write(&home, "rules/human/words.md", "# Words");
    let start = || Start { data_folder: Some(data.clone()), claude_folder: Some(home.clone()), longest_wait: LONG_WAIT, ..Start::default() };
    let mut program: Program<AppState> = opened_with(&folder, start());
    let group = |name: &str| RowKey::Group(name.to_string());
    // The project has rules alone, and Claude's alone: they open with it.
    for (at, key) in [RowKey::List(List::Todos), group("todos/done"), RowKey::List(List::SkillsAndRules), group("project"), RowKey::AiFile(".claude/rules/ai/levels.md".to_string())].into_iter().enumerate() {
        tap_row(&mut program, &key, 2.0 + at as f64);
    }
    rest(&mut program);
    // The percents of Todos and of the folders are of the whole project:
    // they come once it was looked through.
    let without_sums = |program: &Program<AppState>| -> Vec<String> { side_pane(program).into_iter().map(|line| if line.starts_with("Todos") || line.starts_with("  docs") { line.split(" | ").next().unwrap_or_default().to_string() } else { line }).collect() };
    let left: Vec<String> = without_sums(&program);
    assert_eq!(left[..10], ["Todos", "  todo-tree.md | 50% | 1 of 2 · 1 todo", "  Done | 1", "    todo-menu.md | 100% | 1 of 1", "Skills & rules", "  Project", "    Rules | 1", "      Claude's | 1", "        levels.md", "  System"]);
    let picked: Vec<ItemKey> = tree_ui(&program).selected_keys(TREE.lists);
    program.quitting();
    let mut again: Program<AppState> = storvald::program(start()).expect("the pages can be shown");
    frame(&mut again, 0.0);
    assert_eq!((without_sums(&again), tree_ui(&again).selected_keys(TREE.lists)), (left.clone(), picked));
    rest(&mut again);
    assert_eq!(without_sums(&again), left);
}

/// "Skills & rules" has what an AI agent reads: the project's, then those of
/// every project, the person's own before Storvald's. A press opens a file, one
/// of the person's own too, which lies in no project. A file that comes or goes
/// is followed, and an open one shows what it says now.
///
/// Red when a file of either is missing, or one outside the project says
/// "Missing file".
#[test]
fn skills_and_rules_lists_what_an_agent_reads() {
    let folder: PathBuf = project("rules");
    let home: PathBuf = folder.parent().expect("a folder of the test's own").join("home");
    let _ = std::fs::remove_dir_all(&home);
    write(&folder, "CLAUDE.md", "# Moon Lander");
    write(&folder, ".claude/rules/human/code.md", "# Code");
    write(&folder, ".claude/memory/ai/public/MEMORY.md", "- [Fuel](fuel.md)");
    write(&folder, ".claude/memory/ai/public/fuel.md", "# Fuel");
    write(&folder, ".claude/skills/land/SKILL.md", "# Land");
    write(&home, "rules/ai/words.md", "# Words");
    let mut program: Program<AppState> = opened_with(&folder, Start { claude_folder: Some(home.clone()), ..Start::default() });
    let group = |name: &str| RowKey::Group(name.to_string());
    let list: RowKey = RowKey::List(List::SkillsAndRules);
    // What lies alone in "Memory" opens with it.
    for (at, key) in [list.clone(), group("project"), group("system"), group("system/rules"), group("system/rules/ai"), group("project/skills"), group("project/memory"), group("project/rules")].iter().enumerate() {
        tap_row(&mut program, key, 2.0 + at as f64);
    }
    rest(&mut program);
    let listed = |program: &Program<AppState>| -> Vec<String> { side_pane(program).into_iter().skip_while(|line| line != "Skills & rules").take_while(|line| line != "Files").collect() };
    let skills: String = format!("    Skills | {}", storvald::system_set::SKILLS.len());
    let rows: [&str; 17] = ["Skills & rules", "  Project", "    Rules | 2", "      Yours | 1", "      CLAUDE.md", "    Memory | 1", "      Public | 1", "        MEMORY.md", "        fuel.md", "    Skills | 1", "      land", "  System", "    Rules | 6", "      Claude's | 1", "        words.md", "      Storvald's | 5", &skills];
    assert_eq!(listed(&program), rows);

    // A skill's row says its name and opens its file.
    tap_row(&mut program, &RowKey::AiFile(".claude/skills/land/SKILL.md".to_string()), 20.0);
    assert_eq!(file_shows(&mut program, ".claude/skills/land/SKILL.md"), ("markdown", "# Land".to_string()));
    let words: String = format!("{}/rules/ai/words.md", home.display().to_string().replace('\\', "/"));
    let key: RowKey = RowKey::AiFile(words.clone());
    double_tap_row(&mut program, &key, 21.0);
    assert_eq!(file_shows(&mut program, &words), ("markdown", "# Words".to_string()));
    write(&home, "rules/ai/words.md", "# Short words");
    write(&home, "rules/ai/more.md", "# More");
    assert!(program.files_changed(&[home.join("rules/ai/words.md"), home.join("rules/ai/more.md")]), "the page asked to hear of the person's own rules");
    rest(&mut program);
    assert_eq!(file_shows(&mut program, &words).1, "# Short words");
    assert_eq!(listed(&program)[13..], ["      Claude's | 2", "        more.md", "        words.md", "      Storvald's | 5", skills.as_str()]);

    // Another file, then this one's tab again: the side pane picks its row.
    tap_row(&mut program, &RowKey::AiFile("CLAUDE.md".to_string()), 23.0);
    let at: PointEpx = tab_of(&program, "words.md");
    tap_at(&mut program, at, 24.0);
    rest(&mut program);
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&key)]);

    // With its list closed no row is picked, and no list opens by itself.
    tap_row(&mut program, &list, 25.0);
    let at: PointEpx = tab_of(&program, "CLAUDE.md");
    tap_at(&mut program, at, 26.0);
    rest(&mut program);
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [file_key("CLAUDE.md")], "Files is open, and has it");
    let at: PointEpx = tab_of(&program, "words.md");
    tap_at(&mut program, at, 27.0);
    rest(&mut program);
    assert!(tree_ui(&program).selected_keys(TREE.lists).is_empty());
    assert!(!tree_ui(&program).is_opened(TREE.lists, &ItemKey::from(&list)));
}

/// What Storvald carries is listed for every project with nothing of the
/// person's on the disk: each file opens, says in the place of a path what it is, and has
/// no path to copy. It is there again after a restart, its row picked.
///
/// Red when its rows wait for a first session of Claude, when a file of it says
/// "Missing file", or when Files is searched for it.
#[test]
fn storvalds_own_rules_and_skills_can_be_read() {
    let folder: PathBuf = project("carried");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let _ = std::fs::remove_dir_all(&data);
    let start = || Start { data_folder: Some(data.clone()), ..Start::default() };
    let mut program: Program<AppState> = opened_with(&folder, start());
    let group = |name: &str| RowKey::Group(name.to_string());
    // The project has none, so "System" opens with the list, and "Storvald's"
    // with the row it is alone in.
    for (at, key) in [RowKey::List(List::SkillsAndRules), group("system/rules"), group("system/skills")].iter().enumerate() {
        tap_row(&mut program, key, 2.0 + at as f64);
    }
    rest(&mut program);
    let rows: Vec<String> = side_pane(&program);
    let skills: String = format!("      Storvald's | {}", storvald::system_set::SKILLS.len());
    for expected in ["  System", "      Storvald's | 5", "        bool-names.md", "        ui-text.md", &skills, "        doc"] {
        assert!(rows.iter().any(|row| row == expected), "`{expected}` in {rows:?}");
    }
    let (rule, skill): (&str, &str) = ("storvald:/rules/ui-text.md", "storvald:/skills/doc/SKILL.md");
    let line = |program: &Program<AppState>, path: &str| -> (String, bool) {
        let ui: &PageUi = content(program);
        let pane: NodeId = ui.row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("its pane");
        let file = PROJECT.open_files.at(pane);
        (ui.text_of(file.file_path).unwrap_or_default().to_string(), rect(ui, file.copy_path).w > Epx::ZERO)
    };
    double_tap_row(&mut program, &RowKey::AiFile(rule.to_string()), 20.0);
    assert_eq!(file_shows(&mut program, rule), ("markdown", storvald::system_set::carried_text(rule).expect("Storvald carries it")));
    assert_eq!(line(&program, rule), ("Part of Storvald. Claude follows it in every session.".to_string(), false));
    double_tap_row(&mut program, &RowKey::AiFile(skill.to_string()), 22.0);
    let (shown_as, text) = file_shows(&mut program, skill);
    assert!(shown_as == "markdown" && text.starts_with("> ") && text.contains("\n\n# "), "{text}");
    assert_eq!(line(&program, skill).0, "Part of Storvald. Claude uses it when it fits, or when you type /storvald:doc.");
    // Storvald's skills fold away: with them open, the project's last file is
    // under the window's lower edge.
    tap_row(&mut program, &group("system/skills"), 23.0);
    rest(&mut program);
    double_tap_file(&mut program, "readme.md", 24.0);
    assert_eq!(line(&program, "readme.md"), ("readme.md".to_string(), true));
    let at: PointEpx = tab_of(&program, "ui-text.md");
    tap_at(&mut program, at, 26.0);
    rest(&mut program);
    let picked = |program: &Program<AppState>| tree_ui(program).selected_keys(TREE.lists);
    assert_eq!(picked(&program), [ItemKey::from(&RowKey::AiFile(rule.to_string()))]);

    program.focus_lost();
    let mut program: Program<AppState> = storvald::program(start()).expect("the pages can be shown");
    frame(&mut program, 0.0);
    read_to_the_end(&mut program);
    assert_eq!(program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page").open_files(), [rule, skill, "readme.md"]);
    assert_eq!(file_shows(&mut program, rule).0, "markdown");
    assert_eq!(picked(&program), [ItemKey::from(&RowKey::AiFile(rule.to_string()))]);
}

/// Two presses in a row on the side pane's row `key`.
fn double_tap_row(program: &mut Program<AppState>, key: &RowKey, t: f64) {
    tap_row(program, key, t);
    tap_row(program, key, t + 0.2);
}

/// A project in Git with private memory or rules says so: how many, on the
/// closed "Skills & rules", and in words over the project's part of it. A
/// press on the words shows the files. When Git would commit them it says
/// that. Both go with the last file, and a project in no repository has
/// neither.
///
/// Red when an index alone counts, when the words say "will not be
/// committed" of files Git does not ignore, or when they stay once the files
/// are gone.
#[test]
fn private_memory_and_rules_are_warned_of() {
    let folder: PathBuf = project("private");
    let private: &str = ".claude/memory/ai/private";
    write(&folder, &format!("{private}/MEMORY.md"), "");
    write(&folder, ".gitignore", "/.claude/memory/ai/private/\nCLAUDE.local.md\n");
    let mut program: Program<AppState> = opened(&folder);
    let list: RowKey = RowKey::List(List::SkillsAndRules);
    let says = |program: &Program<AppState>| side_row_says(program, &list).0;
    let words = |program: &Program<AppState>| program.child_page::<ProjectPage>(shown_box(program)).expect("the project's page").side_rows().iter().find(|row| row.key == RowKey::PrivateNote).map(|row| row.title.clone());
    let tell = |program: &mut Program<AppState>, files: &[&str]| {
        program.files_changed(&files.iter().map(|file| folder.join(file)).collect::<Vec<_>>());
        rest(program);
    };
    assert_eq!((says(&program), words(&program)), (vec!["Skills & rules".to_string()], None), "an index alone");
    let (phone, shop): (String, String) = (format!("{private}/phone.md"), format!("{private}/shop.md"));
    write(&folder, &phone, "# Phone");
    write(&folder, &shop, "# Shop");
    write(&folder, "CLAUDE.local.md", "# Mine");
    tell(&mut program, &[&phone, &shop, "CLAUDE.local.md"]);
    assert_eq!(says(&program), ["Skills & rules", "3 private"]);
    assert_eq!(words(&program).as_deref(), Some("This project has private memory or rules, which will not be committed."));

    for (at, key) in [list.clone(), RowKey::Group("project".to_string())].iter().enumerate() {
        tap_row(&mut program, key, 2.0 + at as f64);
    }
    let (_, note): (NodeId, RectEpx) = side_row(&program, &RowKey::PrivateNote);
    assert_eq!(note.h, Epx(40.0));
    let label: RectEpx = { let ui: &PageUi = tree_ui(&program); let row: NodeId = side_row(&program, &RowKey::PrivateNote).0; ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Label).map(|node| rect(ui, node)).find(|label| label.h > Epx::ZERO).expect("its words") };
    assert!(label.bottom() <= note.bottom() && label.h > Epx(20.0), "both lines fit the row: {label:?} in {note:?}");
    tap_row(&mut program, &RowKey::PrivateNote, 4.0);
    rest(&mut program);
    let shown: Vec<RowKey> = shown_rows(&program);
    for path in [&phone, &shop, &"CLAUDE.local.md".to_string()] {
        assert!(shown.contains(&RowKey::AiFile(path.clone())), "{path} shows: {shown:?}");
    }
    assert_eq!(shown_path(&program), None, "the words are no file");

    // Git told to ignore them no more.
    write(&folder, ".gitignore", "target/\n");
    tell(&mut program, &[".gitignore"]);
    assert_eq!(words(&program).as_deref(), Some("Git does not ignore this project's private memory or rules: a commit would take them."));
    write(&folder, ".gitignore", "/.claude/memory/ai/private/\nCLAUDE.local.md\n");
    tell(&mut program, &[".gitignore"]);
    assert!(words(&program).is_some_and(|words| words.contains("will not be committed")));

    for path in [&phone, &shop, "CLAUDE.local.md"] {
        std::fs::remove_file(folder.join(path)).expect("the file can be deleted");
    }
    tell(&mut program, &[&phone, &shop, "CLAUDE.local.md"]);
    assert_eq!((says(&program), words(&program)), (vec!["Skills & rules".to_string()], None));

    // No repository: nothing is committed, so nothing is left out.
    write(&folder, &phone, "# Phone");
    std::fs::remove_dir_all(folder.join(".git")).expect("the folder can be deleted");
    tell(&mut program, &[&phone, ".git"]);
    assert_eq!((says(&program), words(&program)), (vec!["Skills & rules".to_string()], None));
}

/// The side pane drawn with its lists open, for a look by eye:
/// `target/pictures/side_pane.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_side_pane_is_drawn() {
    let folder: PathBuf = project("side_pane_picture");
    let home: PathBuf = folder.parent().expect("a folder of the test's own").join("home");
    let _ = std::fs::remove_dir_all(&home);
    write(&folder, "docs/todo-levels.md", "- DONE a\n- TODO b\n- LATER c\n");
    write(&folder, "docs/todo-audio.md", "- DONE a\n- DONE b\n");
    write(&folder, "docs/todo-DONE-menu.md", "- DONE a\n");
    write(&folder, ".gitignore", ".claude/memory/ai/private/\n");
    write(&folder, ".claude/rules/human/code.md", "# Code");
    write(&folder, ".claude/memory/ai/public/fuel.md", "# Fuel");
    write(&folder, ".claude/memory/ai/private/phone.md", "# Phone");
    write(&folder, ".claude/skills/land/SKILL.md", "# Land");
    write(&home, "rules/storvald/treat-repos-as-public.md", "# Public");
    let mut program: Program<AppState> = opened_with(&folder, Start { claude_folder: Some(home), ..Start::default() });
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let draw = |program: &mut Program<AppState>, name: &str| {
        for _ in 0..30 {
            program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0);
        }
        let picture: Picture = gpu.draw_program(program).expect("the window is drawn");
        picture.save_png(&Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
        picture
    };
    draw(&mut program, "side_pane_closed.png");
    let group = |name: &str| RowKey::Group(name.to_string());
    for (at, key) in [RowKey::List(List::Todos), RowKey::List(List::SkillsAndRules), group("project"), group("project/memory"), group("system"), group("system/rules")].iter().enumerate() {
        tap_row(&mut program, key, 2.0 + at as f64);
    }
    let picture: Picture = draw(&mut program, "side_pane.png");
    // As much of a row as the picture holds: with each rule Storvald carries, the last rows lie lower.
    let warns = |row: RectEpx| (row.y.0 as u32..(row.bottom().0 as u32).min(picture.height)).any(|y| (row.x.0 as u32..(row.right().0 as u32).min(picture.width)).any(|x| { let [red, green, blue, _] = picture.at(x, y); is_near([red, green, blue], 0xF2B35A) }));
    assert!(warns(side_row(&program, &RowKey::List(List::SkillsAndRules)).1) && warns(side_row(&program, &RowKey::PrivateNote).1), "the count and the words in the color of a warning");
    assert!(!warns(side_row(&program, &RowKey::List(List::Files)).1));
}

/// A folder's row says how much of all the todo files in it is done, at
/// any depth, whether it is open or closed, and the project's own total
/// stands beside its name. It follows a save, a new file and a deleted
/// folder; what git ignores counts nowhere.
#[test]
fn a_folder_says_how_much_of_the_todo_files_in_it_is_done() {
    let folder: PathBuf = project("sums");
    let write = |file: &str, text: &str| {
        let path: PathBuf = folder.join(file);
        std::fs::create_dir_all(path.parent().expect("a file lies in a folder")).expect("the folder can be made");
        std::fs::write(path, text).expect("the file can be written");
    };
    write("docs/todo-plan.md", "- DONE a\n- DONE b\n- DONE c\n");
    write("docs/deep/down/TODO-more.md", "- TODO a\n");
    write("target/doc/todo-other.md", "- TODO another's\n");
    write("docs/guide.md", "- TODO an example of an item\n");
    write(".gitignore", "target/\n");
    let mut program: Program<AppState> = opened(&folder);
    let percent = |program: &Program<AppState>, path: &str| row_says(program, path).0.last().cloned().filter(|word| word.ends_with('%'));
    let total = |program: &Program<AppState>| tree_ui(program).text_of(TREE.project_percent).unwrap_or("").to_string();
    let tell = |program: &mut Program<AppState>, files: &[&str]| {
        program.files_changed(&files.iter().map(|file| folder.join(file)).collect::<Vec<_>>());
        rest(program);
    };
    // Every folder is closed.
    assert_eq!(percent(&program, "docs"), Some("75%".to_string()), "3 of 4 items, not the middle of 100% and 0%");
    assert_eq!((percent(&program, "src"), percent(&program, "target")), (None, None));
    assert_eq!(total(&program), "75%");
    assert_eq!(row_of(&program, "docs").1.h, Epx(25.0), "no bar: as high as any row");

    // Saved deep down, with `docs` closed.
    write("docs/deep/down/TODO-more.md", "- DONE a\n");
    tell(&mut program, &["docs/deep/down/TODO-more.md"]);
    assert_eq!((percent(&program, "docs"), total(&program)), (Some("100%".to_string()), "100%".to_string()));

    // A new file in a closed folder, a folder that is moved in whole, and
    // a build's output.
    write("docs/deep/todo.md", "- TODO a\n- TODO b\n- TODO c\n- TODO d\n");
    tell(&mut program, &["docs/deep/todo.md"]);
    assert_eq!(percent(&program, "docs"), Some("50%".to_string()));
    write("src/notes/todo.md", "- TODO a\n");
    tell(&mut program, &["src/notes"]);
    write("target/doc/TODO-more.md", "- TODO another's\n");
    tell(&mut program, &["target/doc/TODO-more.md", "target"]);
    assert_eq!((percent(&program, "docs"), percent(&program, "src"), percent(&program, "target")), (Some("50%".to_string()), Some("0%".to_string()), None));
    tap_file(&mut program, "docs", 2.0);
    tap_file(&mut program, "docs/deep", 3.0);
    assert_eq!((percent(&program, "docs/deep"), percent(&program, "docs/deep/down")), (Some("20%".to_string()), Some("100%".to_string())));

    std::fs::remove_dir_all(folder.join("docs/deep")).expect("the folder can be deleted");
    std::fs::remove_dir_all(folder.join("src/notes")).expect("the folder can be deleted");
    tell(&mut program, &["docs/deep", "src/notes"]);
    assert_eq!((percent(&program, "docs"), percent(&program, "src"), total(&program)), (Some("100%".to_string()), None, "100%".to_string()));
}

/// A folder of many large trackers opens with all their bars in that
/// frame: they were counted as the project was looked through. When all
/// of them are saved at once (a checkout) they are counted over several
/// frames, with no touch.
#[test]
fn many_trackers_are_counted_over_frames() {
    let folder: PathBuf = project("many_trackers");
    for number in 0..60 {
        std::fs::write(folder.join(format!("docs/todo-{number:02}.md")), "- DONE one\n- TODO two\n".repeat(20_000)).expect("the file can be written");
    }
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "docs", 2.0);
    assert_eq!(program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page").rows().len(), 66);
    let counted = |program: &Program<AppState>| (0..60).filter(|number| program.child_page::<ProjectPage>(shown_box(program)).expect("the project's page").progress(&format!("docs/todo-{number:02}.md")).is_some()).count();
    assert_eq!(counted(&program), 60);
    assert_eq!(row_says(&program, "docs/todo-00.md").0[1], "50%");

    let mut saved: Vec<PathBuf> = Vec::new();
    for number in 0..60 {
        saved.push(folder.join(format!("docs/todo-{number:02}.md")));
        std::fs::write(&saved[number], "- DONE one\n- DONE two\n".repeat(20_000)).expect("the file can be written");
    }
    program.files_changed(&saved);
    let done = |program: &Program<AppState>| (0..60).filter(|number| program.child_page::<ProjectPage>(shown_box(program)).expect("the project's page").progress(&format!("docs/todo-{number:02}.md")).is_some_and(|progress| progress.percent() == 100)).count();
    assert!(done(&program) < 60, "not all in one frame");
    rest(&mut program);
    assert_eq!(done(&program), 60);
    assert_eq!(row_says(&program, "docs").0.last().map(String::as_str), Some("100%"));
}

/// A row is lit on all of its width, the room before its name too:
/// under the mouse, while it is pressed, and when it is picked.
///
/// Red when one of the three looks is written where it starts after the
/// row's indent (the template's body), or when the press shows a color
/// of its own beside the row's.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_row_is_lit_from_edge_to_edge() {
    let folder: PathBuf = project("lit");
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "src", 2.0);
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let row: RectEpx = row_of(&program, "src/main.rs").1;
    let y: Epx = row.y + row.h / 2.0;
    let at: PointEpx = PointEpx { x: row.right() - Epx(40.0), y };
    let pictures: &Path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    let check = |program: &mut Program<AppState>, look: &str, color: [u8; 4]| {
        for _ in 0..30 {
            frame(program, 1.0 / 60.0);
        }
        let picture: Picture = gpu.draw_program(program).expect("the window is drawn");
        picture.save_png(&pictures.join(format!("project_row_{look}.png"))).expect("the picture is saved");
        for x in [row.x + Epx(1.0), row.x + Epx(14.0), row.right() - Epx(2.0)] {
            assert_eq!(picture.at(x.0 as u32, y.0 as u32), color, "a row {look}, {x:?} from the left");
        }
    };
    program.mouse_moved(at, 3.0, Mods::NONE);
    check(&mut program, "hovered", [0x31, 0x34, 0x3C, 0xFF]);
    program.mouse_button(Buttons::PRIMARY, true, at, 4.0, Mods::NONE);
    // `$pick`: 36 % of the accent over the page's color.
    check(&mut program, "pressed", [0x34, 0x4D, 0x79, 0xFF]);
    program.mouse_button(Buttons::PRIMARY, false, at, 5.0, Mods::NONE);
    check(&mut program, "picked", [0x34, 0x4D, 0x79, 0xFF]);
}

/// What an open file's pane shows is what the file holds: Markdown as it
/// reads, any other text as text, whatever its name, a picture's pixels,
/// and of any other file what it is and how large.
#[test]
fn an_open_file_shows_what_it_holds() {
    let folder: PathBuf = project("holds");
    Picture { width: 40, height: 20, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: [200, 100, 50, 255].repeat(800).into_boxed_slice() } }.save_png(&folder.join("art.png")).expect("the picture can be written");
    let png: Vec<u8> = std::fs::read(folder.join("art.png")).expect("the picture can be read");
    std::fs::write(folder.join("broken.png"), &png[..40]).expect("the file can be written");
    std::fs::write(folder.join("tool.exe"), [b'M', b'Z', 0, 0].repeat(512)).expect("the file can be written");
    std::fs::write(folder.join("LICENSE"), "Do as you like").expect("the file can be written");
    std::fs::write(folder.join("none.txt"), "").expect("the file can be written");
    let mut program: Program<AppState> = opened(&folder);
    let mut t: f64 = 2.0;
    let mut shows = |program: &mut Program<AppState>, path: &str| -> (&'static str, String) {
        t += 1.0;
        tap_file(program, path, t);
        assert_eq!(shown_path(program), Some(path.to_string()));
        file_shows(program, path)
    };
    assert_eq!(shows(&mut program, "readme.md"), ("markdown", "# Moon Lander".to_string()));
    assert_eq!(shows(&mut program, "Cargo.toml"), ("code", "[package]".to_string()));
    assert_eq!(shows(&mut program, "LICENSE"), ("code", "Do as you like".to_string()));
    assert_eq!(shows(&mut program, "none.txt"), ("code", String::new()), "an empty file is there to type in");
    assert_eq!(shows(&mut program, "tool.exe"), ("note", "EXE file, 2 KB\nStorvald does not show this kind of file.".to_string()));
    let (kind, words) = shows(&mut program, "broken.png");
    assert!(kind == "note" && words.starts_with("PNG file, 40 bytes\nCannot show picture `broken.png`. "), "{words}");
    // No larger than it is, in a pane with more room.
    assert_eq!(shows(&mut program, "art.png").0, "picture");
    let picture: RectEpx = in_file(&mut program, "art.png", |_, host| rect(host.ui, FILE.picture));
    assert_eq!((picture.w, picture.h), (Epx(40.0), Epx(20.0)));
}

/// A press shows a file in the one temporary pane; a double press keeps it,
/// and the next file then gets a pane of its own. A double press on the
/// pane's tab keeps it too, and its name is in italic until then.
///
/// Red too when the two clicks must come faster than the system asks for.
#[test]
fn a_file_that_is_looked_at_gives_its_pane_to_the_next() {
    let folder: PathBuf = project("look");
    let mut program: Program<AppState> = opened(&folder);
    let open = |program: &Program<AppState>| -> (Vec<String>, Option<String>) {
        let page: &ProjectPage = program.child_page::<ProjectPage>(shown_box(program)).expect("the project's page");
        (page.open_files().to_vec(), page.temporary_files().first().cloned())
    };
    let both = |files: &[&str], temporary: Option<&str>| (files.iter().map(|file| file.to_string()).collect::<Vec<String>>(), temporary.map(str::to_string));
    tap_file(&mut program, "readme.md", 2.0);
    assert_eq!(open(&program), both(&["readme.md"], Some("readme.md")));
    tap_file(&mut program, "Cargo.toml", 3.0);
    assert_eq!(open(&program), both(&["Cargo.toml"], Some("Cargo.toml")), "the same pane");
    assert_eq!(shown_path(&program), Some("Cargo.toml".to_string()));
    assert_eq!(file_shows(&mut program, "Cargo.toml").1, "[package]", "with the new file in it");
    double_click_file(&mut program, "Cargo.toml", 4.0, 0.55);
    assert_eq!(open(&program), both(&["Cargo.toml"], Some("Cargo.toml")), "two clicks");
    double_click_file(&mut program, "Cargo.toml", 5.5, 0.45);
    assert_eq!(open(&program), both(&["Cargo.toml"], None));
    tap_file(&mut program, "readme.md", 7.0);
    assert_eq!(open(&program), both(&["Cargo.toml", "readme.md"], Some("readme.md")));

    // The tab of `readme.md`: the one whose title is in italic.
    let titles = |program: &Program<AppState>| -> Vec<(String, bool, RectEpx)> {
        let ui: &PageUi = content(program);
        (0..ui.page.nodes.len())
            .map(NodeId::from_index)
            .filter(|node| ui.page.nodes[node.index()].kind == Kind::Label && ui.page.str(ui.page.nodes[node.index()].name).ends_with("/title"))
            .filter(|node| rect(ui, *node).w > Epx::ZERO && rect(ui, *node).y < rect(ui, PROJECT.side_pane).y)
            .map(|node| (ui.text_of(node).unwrap_or_default().to_string(), ui.kept.frame().look().prop(&ui.page, node, PropKey::Italic) == Some(Value::VBool(true)), rect(ui, node)))
            .collect()
    };
    let is_italic = |program: &Program<AppState>, name: &str| titles(program).into_iter().find(|(title, ..)| title == name).unwrap_or_else(|| panic!("a tab named {name}: {:?}", titles(program))).1;
    assert!(is_italic(&program, "readme.md") && !is_italic(&program, "Cargo.toml"));
    let tab: PointEpx = titles(&program).into_iter().find(|(title, ..)| title == "readme.md").expect("a tab").2.center();
    tap_at(&mut program, tab, 8.0);
    tap_at(&mut program, tab, 8.2);
    assert_eq!(open(&program), both(&["Cargo.toml", "readme.md"], None));
    assert!(!is_italic(&program, "readme.md"));

    // As slow as this person's system lets a double click be.
    program.set_device(Arc::new(FixedDeviceFacts { double_click_time: Duration::from_millis(900), ..FixedDeviceFacts::DEFAULT }));
    tap_file(&mut program, "docs", 14.0);
    read_to_the_end(&mut program);
    double_click_file(&mut program, "docs/plan.md", 16.0, 0.8);
    assert_eq!(open(&program), both(&["Cargo.toml", "readme.md", "docs/plan.md"], None));
}

/// Each group of tabs has a file of its own that was looked at: one opened in
/// the second group takes the place of that group's, and the first group's
/// stays open. Both come back as such at the next start. A tab dragged into a
/// group that has one is kept there.
///
/// Red when a file opened in one group closes the tab of another.
#[test]
fn each_group_of_tabs_has_a_file_that_is_looked_at() {
    let folder: PathBuf = project("look_in_groups");
    std::fs::write(folder.join("notes.txt"), "Notes").expect("written");
    let groups: &str = r#","layout":{"panes":{"row":[{"width":300,"tabs":["sidePane"]},{"fill":1,"name":"editors","tabs":["file:Cargo.toml"]},{"fill":1,"tabs":["file:docs/plan.md"]}]}}"#;
    let mut program: Program<AppState> = started_with(&folder, r#"["Cargo.toml","docs/plan.md"]"#, groups);
    frame(&mut program, 0.0);
    read_to_the_end(&mut program);
    let open = |program: &Program<AppState>| -> (Vec<String>, Vec<String>) {
        let page: &ProjectPage = program.child_page::<ProjectPage>(shown_box(program)).expect("the project's page");
        (page.open_files().to_vec(), page.temporary_files().to_vec())
    };
    let both = |files: &[&str], temporary: &[&str]| (files.iter().map(|file| file.to_string()).collect::<Vec<String>>(), temporary.iter().map(|file| file.to_string()).collect::<Vec<String>>());
    // A press on the first group's tab, a file; on the second's, a file.
    let first: PointEpx = tab_of(&program, "Cargo.toml");
    tap_at(&mut program, first, 2.0);
    tap_file(&mut program, "readme.md", 3.0);
    let second: PointEpx = tab_of(&program, "plan.md");
    tap_at(&mut program, second, 4.0);
    tap_file(&mut program, "src", 5.0);
    read_to_the_end(&mut program);
    tap_file(&mut program, "src/main.rs", 6.0);
    assert_eq!(open(&program), both(&["Cargo.toml", "docs/plan.md", "readme.md", "src/main.rs"], &["readme.md", "src/main.rs"]), "the first group's stays");
    let is_right = |program: &Program<AppState>, name: &str| tab_of(program, name).x >= tab_of(program, "plan.md").x;
    assert!(!is_right(&program, "readme.md") && is_right(&program, "main.rs"), "each in its group");
    // The next one takes the place of its own group's.
    tap_file(&mut program, "notes.txt", 7.0);
    assert_eq!(open(&program), both(&["Cargo.toml", "docs/plan.md", "readme.md", "notes.txt"], &["readme.md", "notes.txt"]));
    let first: PointEpx = tab_of(&program, "readme.md");
    tap_at(&mut program, first, 8.0);
    tap_file(&mut program, "src/main.rs", 9.0);
    assert_eq!(open(&program), both(&["Cargo.toml", "docs/plan.md", "src/main.rs", "notes.txt"], &["notes.txt", "src/main.rs"]), "in the first group's place");
    // Dragged onto the second group's strip: two of them are there.
    let (from, to): (PointEpx, PointEpx) = (tab_of(&program, "main.rs"), tab_of(&program, "notes.txt"));
    program.mouse_button(Buttons::PRIMARY, true, from, 10.0, Mods::NONE);
    for step in 1..=8 {
        program.mouse_moved(from + (to - from) * (step as f32 / 8.0), 10.0 + f64::from(step) * 0.05, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
    }
    program.mouse_button(Buttons::PRIMARY, false, to, 10.6, Mods::NONE);
    rest(&mut program);
    assert!(is_right(&program, "main.rs"), "dragged there");
    tap_file(&mut program, "readme.md", 12.0);
    assert_eq!(open(&program), both(&["Cargo.toml", "docs/plan.md", "readme.md", "notes.txt"], &["readme.md"]), "the one opened last gave its place, the other is kept");
}

/// A file's text scrolls on until its last line is at the top of its pane, and
/// a Markdown file as it reads until its last words are, as in VS Code. The
/// arrows move the text while four lines still show beyond the caret.
///
/// Red when the last line stops at the bottom of the pane, or the caret goes to
/// the pane's edge before the text moves.
#[test]
fn a_file_scrolls_on_past_its_end() {
    let folder: PathBuf = project("past_the_end");
    let long: String = (0..200).map(|line| format!("line {line}\n\n")).collect::<String>().trim_end().to_string();
    for file in ["long.txt", "long.md"] {
        std::fs::write(folder.join(file), &long).expect("the file can be written");
    }
    let mut program: Program<AppState> = opened(&folder);
    for (path, node, t) in [("long.txt", FILE.code, 2.0), ("long.md", FILE.markdown, 3.0)] {
        tap_file(&mut program, path, t);
        read_file_to_the_end(&mut program, path);
        let view: RectEpx = in_file(&mut program, path, |_, host| rect(host.ui, node));
        // A guess of a height is corrected on the way.
        for _ in 0..4 {
            program.wheel(view.center(), -10_000.0, Mods::NONE);
            frame(&mut program, 1.0 / 60.0);
        }
        let top: usize = in_file(&mut program, path, |_, host| host.ui.place_at_top(node)).expect("a text").0;
        assert_eq!(&long[top..], "line 199", "{path}");
    }
    tap_file(&mut program, "long.txt", 4.0);
    read_file_to_the_end(&mut program, "long.txt");
    in_file(&mut program, "long.txt", |_, host| host.ui.set_scroll(FILE.code, PointEpx::ZERO));
    frame(&mut program, 1.0 / 60.0);
    let view: RectEpx = in_file(&mut program, "long.txt", |_, host| rect(host.ui, FILE.code));
    tap_at(&mut program, PointEpx { x: view.center().x, y: view.y + Epx(24.0) }, 5.0);
    let caret = |program: &mut Program<AppState>| -> RectEpx { in_file(program, "long.txt", |_, host| host.ui.page.caret_box(FILE.code, host.ui.kept.rects())).expect("a caret in view") };
    let line: Epx = caret(&mut program).h;
    for (key, times) in [(Key::Down, 100), (Key::Up, 60)] {
        for _ in 0..times {
            program.key(key, Mods::NONE);
            frame(&mut program, 1.0 / 60.0);
        }
        let caret: RectEpx = caret(&mut program);
        let beyond: f32 = if key == Key::Down { view.bottom() - Epx(16.0) - caret.bottom() } else { caret.y - view.y - Epx(16.0) } / line;
        assert!((4.0..6.0).contains(&beyond), "{key:?}: {beyond} lines beyond the caret");
    }
}

/// A file saved by another program shows what it says now, with nothing
/// pressed, and the reader's place in it stays. One behind a tab is read
/// when its tab is picked, one that is deleted says so and comes back.
#[test]
fn an_open_file_follows_the_disk() {
    let folder: PathBuf = project("saved");
    let long: String = (0..400).map(|line| format!("line {line}\n")).collect();
    std::fs::write(folder.join("long.txt"), &long).expect("the file can be written");
    let mut program: Program<AppState> = opened(&folder);
    double_tap_file(&mut program, "long.txt", 2.0);
    assert_eq!(file_shows(&mut program, "long.txt"), ("code", long.clone()));
    in_file(&mut program, "long.txt", |_, host| host.ui.set_scroll(FILE.code, PointEpx { x: Epx(0.0), y: Epx(2000.0) }));
    rest(&mut program);
    let place = |program: &mut Program<AppState>| in_file(program, "long.txt", |_, host| host.ui.scroll_of(FILE.code).y);
    let was: Epx = place(&mut program);
    assert!(was > Epx(1500.0), "{was:?}");
    let grown: String = format!("new first line\n{long}");
    save(&mut program, &folder, "long.txt", &grown);
    assert_eq!(file_shows(&mut program, "long.txt").1, grown);
    let line: Epx = place(&mut program) - was;
    assert!(line > Epx(10.0) && line < Epx(25.0), "scrolled on by the line that came above: {line:?}");

    tap_file(&mut program, "readme.md", 4.0);
    assert_eq!(file_shows(&mut program, "readme.md").1, "# Moon Lander");
    save(&mut program, &folder, "long.txt", "short");
    assert!(in_file(&mut program, "long.txt", |file, _| file.is_reading()), "its pane does not show: nothing is read");
    tap_file(&mut program, "long.txt", 5.0);
    assert_eq!(file_shows(&mut program, "long.txt").1, "short");

    std::fs::remove_file(folder.join("long.txt")).expect("the file can be deleted");
    assert!(program.files_changed(&[folder.join("long.txt")]));
    rest(&mut program);
    assert_eq!(file_shows(&mut program, "long.txt"), ("note", "Missing file".to_string()));
    save(&mut program, &folder, "long.txt", "back");
    assert_eq!(file_shows(&mut program, "long.txt"), ("code", "back".to_string()));
}

/// A link in a Markdown file opens the file it names in a pane. A link to a
/// web page goes to the browser. One to a file that is not the project's
/// opens nothing: it may be a program.
#[test]
fn a_link_opens_the_file_it_names() {
    let folder: PathBuf = project("links");
    std::fs::write(folder.join("docs/plan.md"), "[art](Art.md#top)\n\n[web](https://example.com)\n\n[tool](file:///C:/tool.exe)\n\n[gone](gone.md)").expect("the file can be written");
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "docs", 2.0);
    double_tap_file(&mut program, "docs/plan.md", 3.0);
    read_file_to_the_end(&mut program, "docs/plan.md");
    let mut t: f64 = 4.0;
    let mut press = |program: &mut Program<AppState>, link: usize| {
        // The links are a line each, from the text's top.
        let text: RectEpx = in_file(program, "docs/plan.md", |_, host| rect(host.ui, FILE.markdown));
        t += 1.0;
        tap_at(program, PointEpx { x: text.x + Epx(32.0), y: text.y + Epx(24.0 + 8.0) + Epx(28.0) * link as f32 }, t);
        rest(program);
    };
    while program.take_platform_ask().is_some() {}
    for link in [3, 2] {
        press(&mut program, link);
        assert_eq!((shown_path(&program), program.take_platform_ask().is_none()), (Some("docs/plan.md".to_string()), true), "link {link} opens nothing");
    }
    press(&mut program, 1);
    assert!(matches!(program.take_platform_ask(), Some(PlatformAsk::OpenUrl { url }) if url == "https://example.com"));
    press(&mut program, 0);
    assert_eq!(shown_path(&program), Some("docs/Art.md".to_string()));
    assert_eq!(file_shows(&mut program, "docs/Art.md"), ("markdown", "# Art".to_string()));
    assert_eq!(program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page").temporary_files(), ["docs/Art.md"]);
}

/// The open files come back at the next start, the temporary one as
/// temporary, and only the one that shows is read.
#[test]
fn open_files_come_back_and_the_one_in_view_is_read() {
    let folder: PathBuf = project("back");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data.clone()), longest_wait: LONG_WAIT, ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        program
    };
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["Cargo.toml","readme.md"],"temporary_files":["readme.md"]}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    let mut program: Program<AppState> = start();
    assert!(!in_file(&mut program, "Cargo.toml", |file, _| file.is_reading()), "in the first frame");
    assert_eq!(shown_path(&program), Some("Cargo.toml".to_string()));
    read_file_to_the_end(&mut program, "Cargo.toml");
    assert_eq!(file_shows(&mut program, "Cargo.toml").1, "[package]");
    assert_eq!(content(&program).rows(PROJECT.open_files).len(), 2, "both have a tab");
    assert!(!has_page(&mut program, "readme.md"), "no page, and nothing read: it is behind a tab");
    read_to_the_end(&mut program);
    tap_file(&mut program, "readme.md", 2.0);
    assert!(!in_file(&mut program, "readme.md", |file, _| file.is_reading()), "its words come with its pane");
    assert_eq!(file_shows(&mut program, "readme.md").1, "# Moon Lander");
    program.quitting();
    let mut program: Program<AppState> = start();
    let page: &ProjectPage = program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page");
    assert_eq!((page.open_files().len(), page.temporary_files()), (2, &["readme.md".to_string()][..]));
    assert_eq!(shown_path(&program), Some("readme.md".to_string()));
    assert_eq!(file_shows(&mut program, "readme.md").1, "# Moon Lander");
}

/// A `.gogo` file whose "Preview" was turned off comes back at the next start
/// with its text alone, and one turned on again with its page.
///
/// Red when a start shows the page of every `.gogo` file again, or keeps one
/// hidden that the person turned back on.
#[test]
fn a_gogo_file_comes_back_with_its_preview_as_it_was_left() {
    let folder: PathBuf = project("preview_left");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Hello\"\n}\n").expect("written");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["ui/menu.gogo"]}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    // Starts Storvald. Returns whether "Preview" over the file is lit, and how
    // wide its page is beside its text.
    let start = || -> (Program<AppState>, bool, Epx) {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data.clone()), longest_wait: LONG_WAIT, ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        read_file_to_the_end(&mut program, "ui/menu.gogo");
        rest(&mut program);
        let is_lit: bool = content(&program).is_checked(preview_button(&program, "ui/menu.gogo"));
        let page_width: Epx = in_file(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, FILE.page_side).w);
        (program, is_lit, page_width)
    };
    let press_preview_and_quit = |mut program: Program<AppState>| {
        let at: PointEpx = content(&program).layout().expect("laid out").rect(preview_button(&program, "ui/menu.gogo")).center();
        tap_at(&mut program, at, 2.0);
        rest(&mut program);
        program.quitting();
    };
    let (program, is_lit, page_width) = start();
    assert!(is_lit && page_width > Epx(100.0), "a file from before \"Preview\" shows its page: {page_width:?}");
    press_preview_and_quit(program);
    let (program, is_lit, page_width) = start();
    assert_eq!((is_lit, page_width), (false, Epx::ZERO), "left with its text alone");
    press_preview_and_quit(program);
    let (_, is_lit, page_width) = start();
    assert!(is_lit && page_width > Epx(100.0), "turned on again: {page_width:?}");
}

/// "Preview" over the open `.gogo` file at `path`.
fn preview_button(program: &Program<AppState>, path: &str) -> NodeId {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("the file has a pane");
    PROJECT.open_files.at(pane).preview_toggle.node()
}

/// Files left side by side are read at the same time, and the first frame
/// waits for them: all show in it.
///
/// Red when the program waits for one file before it reads the next, or when a
/// file is not in the first frame.
#[test]
fn files_side_by_side_are_read_together_and_are_there_in_the_first_frame() {
    let folder: PathBuf = project("together");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("together_data");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    let files: [&str; 3] = ["one.md", "two.rs", "three.json"];
    for file in files {
        std::fs::write(folder.join(file), "a line of some words\n".repeat(1_500)).expect("the file can be written");
    }
    let group = |file: &str, name: &str| format!(r#"{{"fill":1{name},"tabs":["file:{file}"]}}"#);
    let groups: String = [group(files[0], r#","name":"editors""#), group(files[1], ""), group(files[2], "")].join(",");
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["one.md","two.rs","three.json"],"layout":{{"panes":{{"row":[{{"width":300,"tabs":["sidePane"]}},{groups}]}}}}}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    let are_read = |program: &mut Program<AppState>| files.map(|file| !in_file(program, file, |file, _| file.is_reading()));
    let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data), longest_wait: LONG_WAIT, ..Start::default() }).expect("the pages can be shown");
    // One of them may be read by now, on a machine that lets its thread go
    // first.
    assert_ne!(are_read(&mut program), [true; 3], "nobody waited for them");
    frame(&mut program, 0.0);
    assert_eq!(are_read(&mut program), [true; 3], "in the first frame");
}

/// A start on the project in `folder` with `open_files` open, as JSON, and
/// `more` of what `tabs.json` says of it. No frame was made yet.
fn started_with(folder: &Path, open_files: &str, more: &str) -> Program<AppState> {
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("started");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":{open_files}{more}}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    storvald::program(Start { data_folder: Some(data), longest_wait: LONG_WAIT, ..Start::default() }).expect("the pages can be shown")
}

/// A `.gogo` file that comes back at a start is compiled while the window is
/// made, and the first frame has its page.
///
/// Red when the first frame starts the compile: the window waited 15 ms for it.
#[test]
fn a_preview_is_compiled_before_the_first_frame() {
    let folder: PathBuf = project("early_preview");
    write(&folder, "ui/first.gogo", "View first {\n    Label a text=\"one\"\n}\n");
    let mut program: Program<AppState> = started_with(&folder, r#"["ui/first.gogo"]"#, "");
    // The preview's page starts the compile when it is made.
    assert!(in_preview(&mut program, "ui/first.gogo", |_, _| ()).is_some(), "before any frame");
    frame(&mut program, 0.0);
    assert_eq!(in_preview(&mut program, "ui/first.gogo", |preview, _| preview.is_compiling()), Some(false), "in the first frame");
    assert!(in_file(&mut program, "ui/first.gogo", |_, host| rect(host.ui, FILE.preview).w > Epx::ZERO));
}

/// A file that was open and is deleted since has no tab at the next start,
/// behind another or in view. One with typing that was not saved has.
///
/// Red when its tab shows "Missing file", or when the pane that showed it is
/// empty.
#[test]
fn a_file_deleted_meanwhile_has_no_tab_at_the_next_start() {
    let folder: PathBuf = project("deleted");
    let open: &str = r#"["Cargo.toml","gone.md","docs/gone.rs","readme.md"]"#;
    let layout = |picked: usize| format!(r#","temporary_files":["gone.md"],"layout":{{"panes":{{"row":[{{"width":300,"tabs":["sidePane"]}},{{"fill":1,"name":"editors","tabs":["file:Cargo.toml","file:gone.md","file:docs/gone.rs","file:readme.md"],"picked":{picked}}}]}}}}"#);
    for picked in [0, 1, 3] {
        let mut program: Program<AppState> = started_with(&folder, open, &layout(picked));
        rest(&mut program);
        let page: &ProjectPage = program.child_page::<ProjectPage>(shown_box(&program)).expect("the project's page");
        assert_eq!((page.open_files(), page.temporary_files()), (["Cargo.toml".to_string(), "readme.md".to_string()].as_slice(), &[][..]), "{picked}");
        assert_eq!(content(&program).rows(PROJECT.open_files).len(), 2);
        let shown: String = shown_path(&program).expect("a file shows");
        assert!(picked == 1 || shown == ["Cargo.toml", "", "", "readme.md"][picked], "{picked}: {shown}");
        read_file_to_the_end(&mut program, &shown);
        assert!(["[package]", "# Moon Lander"].contains(&file_shows(&mut program, &shown).1.as_str()));
    }
}

/// A large file shows its first screen, in its colors, before all of it was
/// read; it is typed in once it was.
///
/// Red when its pane stays empty for that long, when a letter can be typed in
/// the part that all of it replaces, or when the rest stays plain.
#[test]
fn a_large_file_shows_its_first_screen_first() {
    let folder: PathBuf = project("large");
    let text: String = "fn name() -> u32 { 12 }\n".repeat(60_000);
    write(&folder, "src/large.rs", &text);
    let mut program: Program<AppState> = started_with(&folder, r#"["src/large.rs"]"#, "");
    // How long its text is now, and whether it is still read.
    let shows = |program: &mut Program<AppState>| in_file(program, "src/large.rs", |file, host| (host.ui.source_of(FILE.code).map(str::len), file.is_reading()));
    for _ in 0..4000 {
        frame(&mut program, 1.0 / 60.0);
        if shows(&mut program).0.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let (lines, is_read_on): (Option<usize>, bool) = shows(&mut program);
    assert_eq!(lines, Some(text.len()), "all its lines");
    let type_in_it = |program: &mut Program<AppState>, t: f64| {
        let at: PointEpx = in_file(program, "src/large.rs", |_, host| rect(host.ui, FILE.code).center());
        tap_at(program, at, t);
        program.key(Key::Char('x'), Mods::NONE);
        frame(program, 1.0 / 60.0);
    };
    // On a PC with much to do, the whole read can end between two looks.
    if is_read_on {
        type_in_it(&mut program, 2.0);
        assert_eq!(shows(&mut program).0, Some(text.len()));
    }
    read_file_to_the_end(&mut program, "src/large.rs");
    assert_eq!(shows(&mut program), (Some(text.len()), false));
    type_in_it(&mut program, 4.0);
    assert_eq!(shows(&mut program), (Some(text.len() + 1), false));
}

/// The middle of the tab named `name`, as it shows above an open file's
/// pane: right of the tree, whose rows have titles too.
fn tab_of(program: &Program<AppState>, name: &str) -> PointEpx {
    let ui: &PageUi = content(program);
    let tree: RectEpx = rect(ui, PROJECT.side_pane);
    (0..ui.page.nodes.len())
        .map(NodeId::from_index)
        .filter(|node| ui.page.nodes[node.index()].kind == Kind::Label && ui.page.str(ui.page.nodes[node.index()].name).ends_with("/title"))
        .find(|node| ui.text_of(*node) == Some(name) && rect(ui, *node).w > Epx::ZERO && rect(ui, *node).x > tree.x + tree.w)
        .map(|node| rect(ui, node).center())
        .unwrap_or_else(|| panic!("a tab named {name}"))
}

/// A file's tab shows its cross while it is picked or under the mouse; the
/// side pane's tab never has one. With "Folder names in tabs" on it says small
/// beside its name the folder the file lies in, a file at the project's top
/// none: on the open tabs too, once the project's tab is picked again. With it
/// off, two files of one name say theirs all the same.
///
/// Red when every tab shows its cross, when a tab says its folder though
/// nobody asked, when the setting waits for the next start, or when two tabs
/// look the same.
#[test]
fn a_files_tab_shows_its_cross_under_the_mouse_and_its_folder_when_asked() {
    let folder: PathBuf = project("tab_words");
    write(&folder, "docs/old/plan.md", "# Old");
    let mut program: Program<AppState> = opened(&folder);
    for (at, path) in ["docs", "src", "docs/plan.md", "src/main.rs", "readme.md"].iter().enumerate() {
        double_tap_file(&mut program, path, 2.0 + 2.0 * at as f64);
        if !path.contains('.') {
            // The second press closed the folder.
            tap_file(&mut program, path, 3.0 + 2.0 * at as f64);
        }
    }
    // A tab: its name, its folder when it says one, and whether its cross
    // shows.
    type TabShows = (String, Option<String>, bool);
    // Left to right.
    let tabs = |program: &Program<AppState>| -> Vec<TabShows> {
        let ui: &PageUi = content(program);
        let part = |tab: NodeId, name: &str| ui.page.descendants(tab).find(|node| ui.page.str(ui.page.nodes[node.index()].name).rsplit('/').next() == Some(name)).filter(|node| rect(ui, *node).w > Epx::ZERO && !ui.runtime.resolved().hidden(&ui.page, *node));
        let mut tabs: Vec<(Epx, TabShows)> = (0..ui.page.nodes.len())
            .map(NodeId::from_index)
            .filter(|node| ui.page.nodes[node.index()].kind == Kind::Tab && rect(ui, *node).w > Epx::ZERO)
            .filter_map(|tab| {
                let title: String = ui.text_of(part(tab, "title")?)?.to_string();
                Some((rect(ui, tab).x, (title, part(tab, "folder").and_then(|folder| ui.text_of(folder)).map(str::to_string), part(tab, "close").is_some())))
            })
            .collect();
        tabs.sort_by(|one, other| one.0.0.total_cmp(&other.0.0));
        tabs.into_iter().map(|(_, tab)| tab).collect()
    };
    let tab = |name: &str, folder: Option<&str>, has_cross: bool| (name.to_string(), folder.map(str::to_string), has_cross);
    assert_eq!(tabs(&program), [tab("Project", None, false), tab("plan.md", None, false), tab("main.rs", None, false), tab("readme.md", None, true)]);
    let at: PointEpx = tab_of(&program, "plan.md");
    program.hover(at);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(tabs(&program), [tab("Project", None, false), tab("plan.md", None, true), tab("main.rs", None, false), tab("readme.md", None, true)]);
    program.hover(PointEpx { x: at.x, y: at.y + Epx(300.0) });
    for (shows, folders) in [(true, [Some("docs"), Some("src")]), (false, [None, None])] {
        program.tap(home_tab(&program), 40.0);
        frame(&mut program, 1.0 / 60.0);
        program.app_mut().set_folder_names_in_tabs(shows).expect("kept nowhere");
        let project: NodeId = project_tab(&program, 0);
        let at: RectEpx = program.ui().layout().expect("laid out").rect(project);
        tap_at(&mut program, PointEpx { x: at.x + Epx(12.0), y: at.center().y }, 41.0);
        rest(&mut program);
        assert_eq!(tabs(&program), [tab("Project", None, false), tab("plan.md", folders[0], false), tab("main.rs", folders[1], false), tab("readme.md", None, true)], "the setting is {shows}");
    }
    // A second file of one name: both say their folders, and only they. With
    // it closed, the name is enough again.
    tap_file(&mut program, "docs/old", 60.0);
    double_tap_file(&mut program, "docs/old/plan.md", 61.0);
    rest(&mut program);
    assert_eq!(tabs(&program), [tab("Project", None, false), tab("plan.md", Some("docs"), false), tab("main.rs", None, false), tab("readme.md", None, false), tab("plan.md", Some("old"), true)]);
    program.key(Key::Char('w'), Mods::CTRL);
    rest(&mut program);
    assert_eq!(tabs(&program), [tab("Project", None, false), tab("plan.md", None, false), tab("main.rs", None, false), tab("readme.md", None, true)]);
}

/// Each skill Storvald carries, opened as a file of a project, shows its text
/// and scrolls to its end: the frames on the way lay out each of its blocks.
///
/// Needed because a text is measured when a frame lays it out, and a text can
/// stop the program there: one skill of these once closed the window. A
/// Document lays out only the blocks near its view, so a block far down is
/// measured only when the reader comes to it.
#[test]
fn every_skill_storvald_carries_is_read_to_its_end() {
    let folder: PathBuf = project("skills_read");
    let skills: Vec<Skill> = storvald::skills::bundled();
    assert!(!skills.is_empty());
    for skill in &skills {
        write(&folder, &format!("{}.md", skill.name), &skill.text);
    }
    let mut program: Program<AppState> = opened(&folder);
    for (at, skill) in skills.iter().enumerate() {
        let path: String = format!("{}.md", skill.name);
        tap_file(&mut program, &path, 2.0 + at as f64);
        assert_eq!(file_shows(&mut program, &path), ("markdown", skill.text.clone()));
        let pane: NodeId = content(&program).row_for_key(PROJECT.panes, &ItemKey::from(path.as_str())).expect("its pane");
        let over_text: PointEpx = rect(content(&program), PROJECT.open_files.at(pane).content).center();
        let scroll = |program: &mut Program<AppState>| -> PointEpx { in_file(program, &path, |_, host| host.ui.scroll_of(FILE.markdown)) };
        let mut steps: u32 = 0;
        loop {
            let before: PointEpx = scroll(&mut program);
            // Less than a view at a time: every block comes near it.
            program.wheel(over_text, -5.0, Mods::NONE);
            frame(&mut program, 1.0 / 60.0);
            if scroll(&mut program) == before {
                break;
            }
            steps += 1;
            assert!(steps < 500, "`{path}` has an end");
        }
        assert!(steps > 0, "`{path}` is longer than its view");
    }
}

/// A tab picked by a click selects its file in the tree, the folders it
/// lies in opened and its row in view; a closed tab's place goes to the
/// next tab, and the tree shows that one's file.
///
/// Red when a picked tab leaves the tree's selection where it was, or a
/// file in a closed folder gets no row.
#[test]
fn a_picked_tab_selects_its_file_in_the_tree() {
    let folder: PathBuf = project("follow");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["Cargo.toml","docs/plan.md","readme.md"]}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data.clone()), ..Start::default() }).expect("the pages can be shown");
    frame(&mut program, 0.0);
    read_to_the_end(&mut program);
    let docs: ItemKey = file_key("docs");
    assert!(!tree_ui(&program).is_opened(TREE.lists, &docs), "closed at the start");
    let at: PointEpx = tab_of(&program, "plan.md");
    tap_at(&mut program, at, 2.0);
    rest(&mut program);
    assert_eq!(shown_path(&program), Some("docs/plan.md".to_string()));
    let ui: &PageUi = tree_ui(&program);
    assert!(ui.is_opened(TREE.lists, &docs), "the folder it lies in is open");
    assert_eq!(ui.selected_keys(TREE.lists), [file_key("docs/plan.md")]);
    assert!(ui.row_for_key(TREE.lists, &file_key("docs/plan.md")).is_some(), "its row is made: it is in view");
    let at: PointEpx = tab_of(&program, "readme.md");
    tap_at(&mut program, at, 3.0);
    rest(&mut program);
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [file_key("readme.md")]);
    // Ctrl+W closes the picked tab: the tab before it is picked in its
    // place.
    program.key(Key::Char('w'), Mods::CTRL);
    rest(&mut program);
    assert_eq!(shown_path(&program), Some("docs/plan.md".to_string()));
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [file_key("docs/plan.md")]);
}

/// With two groups of tabs one over the other, a click on the picked tab
/// of the other group, or in its file's page, selects that file in the
/// tree. A click back in the pane of the file the tree showed last leaves
/// the tree where the person put it.
///
/// Red when a click on the other group's picked tab or in its page leaves
/// the tree on the file before, or a click back in the same file's pane
/// moves the tree.
#[test]
fn a_click_in_another_group_selects_its_file_in_the_tree() {
    let folder: PathBuf = project("groups");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    let layout: &str = r#"{"panes":{"row":[{"width":300.0,"tabs":["sidePane"]},{"fill":1.0,"column":[{"fill":1.0,"name":"editors","tabs":["file:Cargo.toml"]},{"fill":1.0,"tabs":["file:docs/plan.md","file:readme.md"]}]}]}}"#;
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["Cargo.toml","docs/plan.md","readme.md"],"layout":{layout}}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data.clone()), ..Start::default() }).expect("the pages can be shown");
    frame(&mut program, 0.0);
    read_to_the_end(&mut program);
    let selected = |program: &Program<AppState>| -> Vec<ItemKey> { tree_ui(program).selected_keys(TREE.lists) };
    let inside = |program: &Program<AppState>, path: &str| -> PointEpx {
        let ui: &PageUi = content(program);
        let pane: NodeId = ui.row_for_key(PROJECT.panes, &ItemKey::from(path)).unwrap_or_else(|| panic!("no pane for `{path}`"));
        rect(ui, PROJECT.open_files.at(pane).content).center()
    };
    let cargo: PointEpx = tab_of(&program, "Cargo.toml");
    let plan: PointEpx = tab_of(&program, "plan.md");
    assert!(cargo.y < plan.y, "one group over the other");
    tap_at(&mut program, plan, 2.0);
    rest(&mut program);
    assert_eq!(selected(&program), [file_key("docs/plan.md")]);
    tap_at(&mut program, cargo, 3.0);
    rest(&mut program);
    assert_eq!(selected(&program), [file_key("Cargo.toml")], "the picked tab of the other group");
    let at: PointEpx = inside(&program, "docs/plan.md");
    tap_at(&mut program, at, 4.0);
    rest(&mut program);
    assert_eq!(selected(&program), [file_key("docs/plan.md")], "a click in the other group's page");
    // A folder's row in the tree, then the same file's page again.
    tap_file(&mut program, "src", 5.0);
    rest(&mut program);
    assert_eq!(selected(&program), [file_key("src")]);
    let at: PointEpx = inside(&program, "docs/plan.md");
    tap_at(&mut program, at, 6.0);
    rest(&mut program);
    assert_eq!(selected(&program), [file_key("src")], "the tree stays where the person put it");
}

/// Draws this repository's own files in the pane, for a look by eye:
/// `target/pictures/file_*.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn files_are_drawn() {
    let folder: PathBuf = project("drawn");
    let repository: &Path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let files = [("docs/todo-gogo-tools.md", "todo-tools.md"), ("crates/storvald/ui/project_page.gogo", "project_page.gogo"), ("website/images/storvald.png", "art.png")];
    std::fs::write(folder.join("tabs.rs"), "fn main() {\n\tif true {\n\t\tprintln!(\"a\");\n\t}\n\tlet a\t= 1;\n\tlet bcd\t= 2;\n}\n").expect("the file can be written");
    for (from, to) in files {
        if let Ok(bytes) = std::fs::read(repository.join(from)) {
            std::fs::write(folder.join(to), bytes).expect("the file can be written");
        }
    }
    let mut program: Program<AppState> = opened(&folder);
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let mut t: f64 = 2.0;
    for (name, is_kept) in [("todo-tools.md", true), ("project_page.gogo", true), ("tabs.rs", true), ("art.png", false)] {
        if !folder.join(name).is_file() {
            continue;
        }
        t += 2.0;
        if is_kept { double_tap_file(&mut program, name, t) } else { tap_file(&mut program, name, t) }
        assert_ne!(file_shows(&mut program, name).0, "note");
        rest(&mut program);
        let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
        picture.save_png(&repository.join("target/pictures").join(format!("file_{name}.png"))).expect("the picture is saved");
    }
}

/// Calls `call` with the preview beside the open `.gogo` file at `path`.
/// `None`: the file's page has no preview.
fn in_preview<R>(program: &mut Program<AppState>, path: &str, call: impl FnOnce(&mut PreviewPage, &mut Host<'_, AppState>) -> R) -> Option<R> {
    in_file(program, path, |_, host| {
        let mut answer: Option<R> = None;
        host.with_child_page(FILE.preview, |preview: &mut PreviewPage, host| answer = Some(call(preview, host)));
        answer
    })
}

/// What the preview beside the open `.gogo` file at `path` shows, once its
/// compile ended: the problem over the page (`None` when there is none) and
/// the words of the page's Label `node` (`None` when no page shows).
fn previewed(program: &mut Program<AppState>, path: &str, node: &str) -> (Option<String>, Option<String>) {
    read_file_to_the_end(program, path);
    let started: std::time::Instant = std::time::Instant::now();
    while in_preview(program, path, |preview, _| preview.is_compiling()).expect("the file has a preview") {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "the compile ends");
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame(program, 1.0 / 60.0);
    }
    frame(program, 1.0 / 60.0);
    in_preview(program, path, |_, host| {
        let is_problem_shown: bool = rect(host.ui, PREVIEW.problem).h > Epx::ZERO;
        let problem: Option<String> = host.ui.source_of(PREVIEW.problem).filter(|_| is_problem_shown).map(str::to_string);
        let mut words: Option<String> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let label: NodeId = host.ui.page.find(node).unwrap_or_else(|| panic!("the page has `{node}`"));
            words = host.ui.text_of(label).map(str::to_string);
        });
        (problem, words)
    })
    .expect("the file has a preview")
}

/// The entry of gogo's error catalog the preview of the open file at
/// `path` shows under its error, as Markdown; `None` while none shows.
fn error_card_shown(program: &mut Program<AppState>, path: &str) -> Option<String> {
    in_preview(program, path, |_, host| host.ui.source_of(PREVIEW.error_card).filter(|_| rect(host.ui, PREVIEW.error_card).h > Epx::ZERO).map(str::to_string)).expect("the file has a preview")
}

/// The preview's error is words the reader selects and copies, exactly as
/// shown, and under it the entry of gogo's error catalog for its code
/// says what it means. The explanation takes the room under the error;
/// with the last good page, half of it, and its bar gives it more. A
/// problem of no code shows no entry.
///
/// Red when the error is a text that cannot be selected, a copy differs
/// from the error, the entry does not show or is another code's, the
/// explanation leaves room unused or takes the last good page's half,
/// its bar moves nothing, or an entry shows for a problem of no code.
#[test]
fn the_previews_error_is_copied_and_explained() {
    let folder: PathBuf = project("error_copy");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Wrong\", font_colr=#FF0000\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    let problem: String = previewed(&mut program, "ui/menu.gogo", "hello").0.expect("the mistake shows");
    assert!(problem.starts_with("ui/menu.gogo:2: error G2001: `font_colr=`"), "{problem}");
    let card: String = error_card_shown(&mut program, "ui/menu.gogo").expect("its entry shows under it");
    assert!(card.starts_with("**Explanation of Error G2001**\n\nUnknown property\n") && !card.contains("\n## "), "one entry, its own: {card}");
    // Its first example: what it says is wrong shows beside the code.
    let mistake: Option<String> = in_preview(&mut program, "ui/menu.gogo", |_, host| {
        let row: NodeId = host.ui.runtime.code_block_row(&host.ui.page, PREVIEW.error_card, 0)?;
        host.ui.source_of(PREVIEW.error_card_gogo_code.at(row).example.problem).map(str::to_string)
    })
    .expect("the file has a preview");
    assert!(mistake.as_deref().is_some_and(|mistake| mistake.contains(", G2001:** ")), "{mistake:?}");
    // The explanation, the last good page, the bar between them, and the
    // preview's own box.
    let rooms = |program: &mut Program<AppState>| -> (RectEpx, RectEpx, RectEpx, RectEpx) {
        in_preview(program, "ui/menu.gogo", |_, host| (rect(host.ui, PREVIEW.error_card), rect(host.ui, PREVIEW.pane), rect(host.ui, PREVIEW.error_split), rect(host.ui, NodeId::new(0)))).expect("the file has a preview")
    };
    let (explained, pane, _, whole) = rooms(&mut program);
    assert!(pane.h == Epx::ZERO && (whole.bottom() - explained.bottom()).0.abs() < 0.5, "no good page yet: the explanation to the bottom: {explained:?} in {whole:?}");
    let at: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.problem).center()).expect("the file has a preview");
    tap_at(&mut program, at, 2.0);
    assert!(program.has_focus(), "a press on the error gives it the keyboard");
    // A Document's selection is found at the next frame's lay-out.
    program.key(Key::Char('a'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    // What Ctrl+C puts on the clipboard (the window's loop asks for it).
    assert_eq!(program.selected_text(), Some(problem), "the error, as shown");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Right\"\n}\n").expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Right".to_string())));
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Right\", font_colr=#FF0000\n}\n").expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert!(previewed(&mut program, "ui/menu.gogo", "hello").0.is_some_and(|problem| problem.ends_with(" Showing last good page.")));
    let (explained, pane, bar, _) = rooms(&mut program);
    assert!(pane.h > Epx(100.0) && (explained.h - pane.h).0.abs() < 1.0 && bar.y >= explained.bottom() - Epx(0.5), "half each, the bar between: {explained:?} {pane:?}");
    let grab: PointEpx = PointEpx { x: bar.x + bar.w / 2.0, y: bar.y + bar.h / 2.0 };
    program.mouse_moved(grab, 3.0, Mods::NONE);
    program.mouse_button(Buttons::PRIMARY, true, grab, 3.1, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    program.mouse_moved(PointEpx { x: grab.x, y: grab.y + Epx(60.0) }, 3.2, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    program.mouse_button(Buttons::PRIMARY, false, PointEpx { x: grab.x, y: grab.y + Epx(60.0) }, 3.3, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    let (taller, _, _, _) = rooms(&mut program);
    assert!((taller.h - explained.h - Epx(60.0)).0.abs() < 1.0, "dragged 60 down: {} to {}", explained.h.0, taller.h.0);
    std::fs::write(folder.join("ui/odd.gogo"), "$ink = #FF0000\n").expect("written");
    open(&mut program, "ui/odd.gogo");
    assert_eq!(previewed(&mut program, "ui/odd.gogo", "name0").0.as_deref(), Some("No View or widget to show."));
    assert_eq!(error_card_shown(&mut program, "ui/odd.gogo"), None, "no code: no entry");
}

/// Whether the open file at `path` shows its preview beside its text, with
/// the bar between them.
fn is_preview_shown(program: &mut Program<AppState>, path: &str) -> bool {
    read_file_to_the_end(program, path);
    in_file(program, path, |_, host| rect(host.ui, FILE.preview).w > Epx::ZERO && rect(host.ui, FILE.split).w > Epx::ZERO)
}

/// Opens the file at `path` in a pane of its own, as a link to it does.
fn open(program: &mut Program<AppState>, path: &str) {
    program.with_child_page::<ProjectPage>(shown_box(program), |project, host| project.open_link(host, path.to_string()));
    frame(program, 1.0 / 60.0);
    frame(program, 1.0 / 60.0);
}

/// A `.gogo` file's text has the page the file makes beside it, with the
/// files it `uses` read from its folder; each such file has a preview of
/// its own, and a Markdown file has none. A save shows the new page; a
/// save with a mistake keeps the last good page, with the mistake and its
/// line over it, also for a mistake in a file it `uses`.
///
/// Red when a `.gogo` file shows no page, two files share one, a save is
/// not followed, a mistake takes the page away or says no line, a `uses`
/// file's save is not followed, or a Markdown file has a preview.
#[test]
fn a_gogo_files_page_shows_beside_its_text() {
    let folder: PathBuf = project("preview");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/look.gogo"), "$ink = #FF0000\n").expect("written");
    std::fs::write(folder.join("ui/menu.gogo"), "uses \"look.gogo\"\nView menu {\n    Label hello text=\"Hello from the menu\", font_color=$ink\n}\n").expect("written");
    std::fs::write(folder.join("ui/about.gogo"), "View about {\n    Label hello text=\"About\"\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "readme.md");
    assert!(!is_preview_shown(&mut program, "readme.md"), "a Markdown file has no preview");
    assert!(in_preview(&mut program, "readme.md", |_, _| ()).is_none(), "nothing compiled for it");
    // Kept open, each in a tab of its own.
    tap_file(&mut program, "ui", 2.0);
    read_to_the_end(&mut program);
    double_tap_file(&mut program, "ui/menu.gogo", 3.0);
    assert!(is_preview_shown(&mut program, "ui/menu.gogo"));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello from the menu".to_string())));
    double_tap_file(&mut program, "ui/about.gogo", 4.0);
    assert!(is_preview_shown(&mut program, "ui/about.gogo"));
    assert_eq!(previewed(&mut program, "ui/about.gogo", "hello"), (None, Some("About".to_string())), "a page of its own");
    tap_file(&mut program, "ui/menu.gogo", 5.0);
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello from the menu".to_string())), "the other file's stays");

    let save = |program: &mut Program<AppState>, path: &str, text: &str| {
        std::fs::write(folder.join(path), text).expect("written");
        assert!(program.files_changed(&[folder.join(path)]));
    };
    save(&mut program, "ui/menu.gogo", "uses \"look.gogo\"\nView menu {\n    Label hello text=\"Saved\", font_color=$ink\n}\n");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Saved".to_string())));
    save(&mut program, "ui/menu.gogo", "uses \"look.gogo\"\nView menu {\n    Label hello text=\"Wrong\", font_colr=$ink\n}\n");
    let (problem, words): (Option<String>, Option<String>) = previewed(&mut program, "ui/menu.gogo", "hello");
    let problem: String = problem.expect("the mistake shows");
    assert!(problem.starts_with("ui/menu.gogo:3: error G2001: ") && problem.ends_with("Showing last good page."), "{problem}");
    assert_eq!(words, Some("Saved".to_string()), "the last good page stays");
    save(&mut program, "ui/menu.gogo", "uses \"look.gogo\"\nView menu {\n    Label hello text=\"Fixed\", font_color=$ink\n}\n");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Fixed".to_string())));
    // The watch says anything may have changed, and nothing did: the page
    // that shows stays, with what was done in it.
    in_preview(&mut program, "ui/menu.gogo", |_, host| {
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let hello: NodeId = host.ui.page.find("hello").expect("the page has its Label");
            host.ui.set_text(hello, "Touched");
        });
    });
    assert!(program.files_changed(std::slice::from_ref(&folder)));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Touched".to_string())), "the same page");
    save(&mut program, "ui/look.gogo", "$ink = #FF0000\n$ink = #00FF00\n");
    let problem: String = previewed(&mut program, "ui/menu.gogo", "hello").0.expect("a mistake in the file it uses shows");
    assert!(problem.starts_with("ui/look.gogo:2: error G6002: "), "{problem}");
    // The project's own picture and font, from the folder of its
    // `Cargo.toml` (here the project's): a picture that is not there shows
    // nothing, and the line over the page says which.
    let picture = |red: u8| Picture { width: 3, height: 2, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: [red, 100, 50, 255].repeat(6).into_boxed_slice() } };
    std::fs::create_dir_all(folder.join("art")).expect("the folder can be made");
    picture(200).save_png(&folder.join("art/moon.png")).expect("the picture can be written");
    let mono: &Path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/Roboto Mono Regular.ttf"));
    std::fs::copy(mono, folder.join("art/mono.ttf")).expect("the font can be copied");
    save(&mut program, "ui/look.gogo", "$ink = #FF0000\n");
    save(&mut program, "ui/menu.gogo", "View menu {\n    Label hello text=\"Pictured\", font=\"res://art/mono.ttf\"\n    Image moon source=\"res://art/moon.png\"\n    Image sun source=\"res://art/sun.png\", width=10, height=10\n}\n");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (Some("Not found: res://art/sun.png".to_string()), Some("Pictured".to_string())));
    // What the page names in the place of each file: the program's key.
    let named = |program: &mut Program<AppState>| -> (Value, Value, Option<String>) {
        in_preview(program, "ui/menu.gogo", |_, host| {
            let mut named: Option<(Value, Value, Option<String>)> = None;
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let page = &host.ui.page;
                let at = |name: &str| page.find(name).unwrap_or_else(|| panic!("the page has `{name}`"));
                let font: Option<String> = match page.prop(at("hello"), PropKey::Font) {
                    Some(Value::VText { text, .. } | Value::VIdent(text)) => Some(page.str(text).to_string()),
                    _ => None,
                };
                named = Some((page.prop(at("moon"), PropKey::Source).expect("a source"), page.prop(at("sun"), PropKey::Source).expect("a source"), font));
            });
            named.expect("a page shows")
        })
        .expect("the file has a preview")
    };
    let (moon, sun, font): (Value, Value, Option<String>) = named(&mut program);
    let Value::VImage(moon) = moon else { panic!("{moon:?}") };
    assert_eq!(sun, Value::VImage(turbodot::gogo::NO_IMAGE), "not there: nothing");
    let images = &program.assets().images;
    assert!(images.name(moon).contains("moon.png#"), "{}", images.name(moon));
    assert_eq!(images.size(moon), Some(turbodot::gogo::WholeSizePx::new(3, 2)), "its size before its pixels");
    assert!(images.pending_bytes(moon).is_some() && images.is_lazy(moon), "its pixels wait for the decode thread");
    let font: String = font.expect("a font");
    assert!(font.contains("mono.ttf#"), "{font}");
    // The picture saved again: the page shows the new one.
    picture(10).save_png(&folder.join("art/moon.png")).expect("the picture can be written");
    assert!(program.files_changed(&[folder.join("art/moon.png")]));
    previewed(&mut program, "ui/menu.gogo", "hello");
    let Value::VImage(saved) = named(&mut program).0 else { panic!("a picture") };
    assert_ne!(saved, moon, "a picture saved again is another");
}

/// A `.gogo` file's own picture is drawn in its preview, read from the
/// project's folder: its pixels reach the window.
///
/// Red when the preview shows the picture's place and not its pixels.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_previews_own_picture_is_drawn() {
    let folder: PathBuf = project("preview_drawn");
    Picture { width: 8, height: 8, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: [250, 20, 20, 255].repeat(64).into_boxed_slice() } }.save_png(&folder.join("art/red.png")).expect("the picture can be written");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu background=#000000 {\n    Label hello text=\"Red\"\n    Image red source=\"res://art/red.png\", width=64, height=64\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Red".to_string())));
    let at: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| {
        let mut at: Option<PointEpx> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| at = Some(rect(host.ui, host.ui.page.find("red").expect("the page has its Image")).center()));
        at.expect("a page shows")
    })
    .expect("the file has a preview");
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    let px: f32 = program.px_per_epx().0;
    let [red, green, blue, _] = picture.at((at.x.0 * px) as u32, (at.y.0 * px) as u32);
    assert!(red > 200 && green < 60 && blue < 60, "the picture's red: ({red}, {green}, {blue})");
}

/// A page whose Image names an SVG of the project: a red square in the
/// middle of a clear 16 x 16, shown 64 wide.
const SHOWS_AN_SVG: &str = "View menu background=#000000 {\n    Label hello text=\"Icon\"\n    Image dot source=\"res://art/dot.svg\", width=64, height=64\n}\n";
const RED_SQUARE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect x="4" y="4" width="8" height="8" fill="#FA1414"/></svg>"##;

/// Where the preview's page shows its Image `dot`, in the window.
#[cfg(target_os = "windows")]
fn svg_shown_at(program: &mut Program<AppState>) -> RectEpx {
    in_preview(program, "ui/menu.gogo", |_, host| {
        let mut at: Option<RectEpx> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| at = Some(rect(host.ui, host.ui.page.find("dot").expect("the page has its Image"))));
        at.expect("a page shows")
    })
    .expect("the file has a preview")
}

/// A `.gogo` file's SVG is imported for its preview, as a build imports
/// a program's: the page shows it, sized by the SVG (64 epx wide here),
/// drawn by the CPU's frame as by the GPU's. Saved with a filter, which
/// the import refuses, the page shows over it the SVG's line and the
/// code, and the error's entry under it.
///
/// Red when the preview reads the SVG as a picture to decode (it shows
/// nothing), or shows no error for one the import refused.
#[cfg(target_os = "windows")]
#[test]
fn a_previews_svg_is_imported_and_a_refused_one_says_why() {
    let folder: PathBuf = project("preview_svg");
    std::fs::create_dir_all(folder.join("art")).expect("the folder can be made");
    std::fs::write(folder.join("art/dot.svg"), RED_SQUARE_SVG).expect("written");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), SHOWS_AN_SVG).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Icon".to_string())));
    let shown: RectEpx = svg_shown_at(&mut program);
    assert_eq!((shown.w, shown.h), (Epx(64.0), Epx(64.0)));
    let picture: Picture = turbodot::debug_cpu_picture(&mut program).expect("the window is drawn");
    let px: f32 = program.px_per_epx().0;
    let at = |x: f32, y: f32| picture.at(((shown.x.0 + x) * px) as u32, ((shown.y.0 + y) * px) as u32);
    let [red, green, blue, _] = at(32.0, 32.0);
    assert!(red > 200 && green < 60 && blue < 60, "the square's red in its middle: ({red}, {green}, {blue})");
    let [red, green, blue, _] = at(4.0, 4.0);
    assert!(red < 40 && green < 40 && blue < 40, "the page's black around the square, where the SVG is clear: ({red}, {green}, {blue})");

    std::fs::write(folder.join("art/dot.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\">\n<defs><filter id=\"b\"><feGaussianBlur stdDeviation=\"1\"/></filter></defs>\n<rect width=\"8\" height=\"8\" filter=\"url(#b)\"/>\n</svg>\n").expect("written");
    assert!(program.files_changed(&[folder.join("art/dot.svg")]));
    let (problem, words) = previewed(&mut program, "ui/menu.gogo", "hello");
    assert_eq!(words, Some("Icon".to_string()), "the page shows, without the SVG");
    let problem: String = problem.expect("why the SVG shows nothing");
    assert!(problem.starts_with("art/dot.svg:3: error A0002:"), "the SVG's file and line, and the code: {problem}");
    let card: String = error_card_shown(&mut program, "ui/menu.gogo").expect("the code's entry");
    assert!(card.starts_with("**Explanation of Error A0002**"), "{card}");
}

/// A page whose anim plays the motion in its Image's SVG, and that SVG:
/// a square that slides to the right, for as long as it is played.
const PLAYS_AN_SVG: &str = "anim slide for=dot\nView menu background=#000000 {\n    Label hello text=\"Icon\"\n    Image dot source=\"res://art/dot.svg\", width=64, height=64, on:show=play(slide)\n}\n";
/// An Image whose SVG says what it shows (`aria-label`) is told to a
/// screen reader by those words, in a page that reads its pictures
/// while it runs: a `.gogo` file's preview. Saved with other words, the
/// Image has the new ones.
///
/// Red when the words of a picture's file never reach the page that
/// shows it, or when the page keeps the words of the file as it was.
#[test]
fn a_previews_image_is_named_by_its_svgs_aria_label() {
    let folder: PathBuf = project("preview_svg_name");
    std::fs::create_dir_all(folder.join("art")).expect("the folder can be made");
    let labeled: String = RED_SQUARE_SVG.replace("<svg ", "<svg aria-label=\"A red square\" ");
    std::fs::write(folder.join("art/dot.svg"), &labeled).expect("written");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), SHOWS_AN_SVG).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Icon".to_string())));
    frame(&mut program, 1.0 / 60.0);
    assert!(program.access_outline().contains("Image \"A red square\""), "{}", program.access_outline());
    std::fs::write(folder.join("art/dot.svg"), labeled.replace("A red square", "A stop sign")).expect("written");
    assert!(program.files_changed(&[folder.join("art/dot.svg")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Icon".to_string())));
    frame(&mut program, 1.0 / 60.0);
    assert!(program.access_outline().contains("Image \"A stop sign\"") && !program.access_outline().contains("A red square"), "{}", program.access_outline());
}

const SLIDING_SQUARE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><style>@keyframes go{to{transform:translateX(8px)}}</style><rect width="8" height="8" fill="#FA1414" style="animation:go 2s linear infinite alternate"/></svg>"##;

/// A `.gogo` file's preview plays the motion in an SVG its page plays,
/// as the program built from it does: the picture's clock runs with the
/// frames. Saved again while it plays, the SVG plays on from its start.
///
/// Red when the preview's import drops the motion, when the preview's
/// page is not told how long the picture plays, or when a saved SVG
/// stops the play.
#[cfg(target_os = "windows")]
#[test]
fn a_previews_svg_plays_its_motion() {
    let folder: PathBuf = project("preview_svg_motion");
    std::fs::create_dir_all(folder.join("art")).expect("the folder can be made");
    std::fs::write(folder.join("art/dot.svg"), SLIDING_SQUARE_SVG).expect("written");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), PLAYS_AN_SVG).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Icon".to_string())));
    // Where the picture's clock is, in seconds; `None` while nothing
    // plays the picture.
    let clock = |program: &mut Program<AppState>| -> Option<f32> {
        in_preview(program, "ui/menu.gogo", |_, host| {
            let mut seconds: Option<f32> = None;
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let dot: NodeId = host.ui.page.find("dot").expect("the page has its Image");
                seconds = host.ui.runtime.resolved().prop(&host.ui.page, dot, turbodot::gogo::PropKey::PictureTime).and_then(|value| value.as_num());
            });
            seconds
        })
        .expect("the file has a preview")
    };
    frame(&mut program, 0.25);
    let before: f32 = clock(&mut program).expect("the picture plays");
    frame(&mut program, 0.25);
    let after: f32 = clock(&mut program).expect("the picture plays");
    assert!((after - before - 0.25).abs() < 1e-3, "a quarter of a second on: {after} after {before}");

    std::fs::write(folder.join("art/dot.svg"), SLIDING_SQUARE_SVG.replace("2s", "3s")).expect("written");
    assert!(program.files_changed(&[folder.join("art/dot.svg")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Icon".to_string())));
    frame(&mut program, 0.25);
    let before: f32 = clock(&mut program).expect("the saved picture plays");
    frame(&mut program, 0.25);
    let after: f32 = clock(&mut program).expect("the saved picture plays");
    assert!((after - before - 0.25).abs() < 1e-3, "the saved picture's clock runs: {after} after {before}");
}

/// A previewed page's SVG is the same pixels in the CPU's first frame as
/// in the GPU's frames: both copy them from the text engine's color
/// atlas, where they were drawn once.
///
/// Red when the CPU draws the SVG in other pixels than the GPU, or not at
/// all.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_previews_svg_is_the_same_pixels_on_the_cpu_and_the_gpu() {
    let folder: PathBuf = project("preview_svg_gpu");
    std::fs::create_dir_all(folder.join("art")).expect("the folder can be made");
    std::fs::write(folder.join("art/dot.svg"), std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/shader.svg")).expect("Storvald's shader icon")).expect("written");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), SHOWS_AN_SVG).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Icon".to_string())));
    let shown: RectEpx = svg_shown_at(&mut program);
    let cpu: Picture = turbodot::debug_cpu_picture(&mut program).expect("the window is drawn");
    let gpu: Picture = Gpu::new().expect("this test needs a GPU adapter").draw_program(&mut program).expect("the window is drawn");
    let px: f32 = program.px_per_epx().0;
    let (left, top) = ((shown.x.0 * px).round() as u32, (shown.y.0 * px).round() as u32);
    let side: u32 = (64.0 * px).round() as u32;
    let mut largest: u8 = 0;
    let mut colored: usize = 0;
    for y in top..top + side {
        for x in left..left + side {
            let (a, b) = (cpu.at(x, y), gpu.at(x, y));
            largest = largest.max((0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0));
            colored += usize::from(a[0] > 100 && a[2] > 100);
        }
    }
    assert!(colored > (side * side / 3) as usize, "the CPU draws the icon's purple: {colored} pixels");
    // Rounding apart: the CPU mixes a texel over the page in whole bytes.
    assert!(largest <= 2, "the CPU's pixels are the GPU's: {largest} apart at most");
}

/// A `.gogo` file's page is laid out on the screen its preview's toolbar
/// picks: a phone's held upright, posed as on that phone (`when
/// screen.portraitMedium`), drawn smaller to fit the pane, in its middle.
/// A press on it reaches the box drawn under it. "Fill" gives the page the
/// pane's size again.
///
/// Red when a picked size is not the page's, the page is drawn past its
/// pane, its screen is the window's, or a press lands where the page would
/// be if it were drawn at its size.
#[test]
fn a_preview_tries_its_page_on_a_phone() {
    let folder: PathBuf = project("preview_phone");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text: &str = "View menu {\n    Column width=fill, height=fill {\n        Label hello text=\"Hello\"\n        Label phoneOnly text=\"Phone\", visibility=gone\n        gap fill\n        Button bottom text=\"Bottom\", toggle=true, width=fill, height=100\n    }\n    when screen.portraitMedium {\n        phoneOnly.visibility = visible\n    }\n}\n";
    std::fs::write(folder.join("ui/menu.gogo"), text).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    let tool = |program: &mut Program<AppState>, tool: NodeId| in_preview(program, "ui/menu.gogo", |_, host| rect(host.ui, tool).center()).expect("the file has a preview");
    // The pane, the page's root as laid out, how it shows, where the
    // window shows the page's Button, and whether the Label only a phone
    // shows is shown.
    let seen = |program: &mut Program<AppState>| -> (RectEpx, RectEpx, Option<turbodot::PageFit>, PointEpx, bool) {
        in_preview(program, "ui/menu.gogo", |_, host| {
            let pane: RectEpx = rect(host.ui, PREVIEW.page);
            let mut seen: Option<(RectEpx, Option<turbodot::PageFit>, PointEpx, bool)> = None;
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let at = |name: &str| host.ui.page.find(name).unwrap_or_else(|| panic!("the page has `{name}`"));
                let is_phone: bool = rect(host.ui, at("phoneOnly")).h > Epx::ZERO;
                seen = Some((rect(host.ui, NodeId::new(0)), host.ui.fit(), host.ui.to_window(rect(host.ui, at("bottom")).center()), is_phone));
            });
            let (root, fit, bottom, is_phone) = seen.expect("a page shows");
            (pane, root, fit, bottom, is_phone)
        })
        .expect("the file has a preview")
    };
    assert!(!seen(&mut program).4, "the window's screen");
    let phone: PointEpx = tool(&mut program, PREVIEW.phone);
    tap_at(&mut program, phone, 2.0);
    frame(&mut program, 1.0 / 60.0);
    let (pane, root, fit, bottom, is_phone): (RectEpx, RectEpx, Option<turbodot::PageFit>, PointEpx, bool) = seen(&mut program);
    assert_eq!((root.w, root.h), (Epx(412.0), Epx(915.0)), "laid out on a phone's screen");
    assert!(is_phone, "posed as on a phone");
    let fit: turbodot::PageFit = fit.expect("drawn smaller");
    assert!((fit.scale - (pane.h / Epx(915.0)).min(pane.w / Epx(412.0))).abs() < 0.001 && fit.scale < 1.0, "{fit:?} in {pane:?}");
    let shown: RectEpx = RectEpx { x: pane.x + fit.offset.x, y: pane.y + fit.offset.y, w: root.w * fit.scale, h: root.h * fit.scale };
    assert!(shown.x >= pane.x && shown.y >= pane.y - Epx(0.01) && shown.x + shown.w <= pane.x + pane.w + Epx(0.01) && shown.y + shown.h <= pane.y + pane.h + Epx(0.01), "{shown:?} in {pane:?}");
    assert!(((shown.x + shown.w / 2.0) - (pane.x + pane.w / 2.0)).0.abs() < 0.01, "in the pane's middle");
    // A press where the window shows the Button turns it on.
    tap_at(&mut program, bottom, 3.0);
    let is_on: bool = in_preview(&mut program, "ui/menu.gogo", |_, host| {
        let mut is_on: bool = false;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let bottom: NodeId = host.ui.page.find("bottom").expect("the page has its Button");
            is_on = host.ui.runtime.has(bottom, turbodot::gogo::runtime::SELECTED);
        });
        is_on
    })
    .expect("the file has a preview");
    assert!(is_on, "the press reached the Button drawn under it");
    // Turned: the phone on its side; a tablet picked next is held as it was, a
    // laptop's window, and so is a phone after it.
    let turn = |program: &mut Program<AppState>, radio: NodeId, t: f64| -> (Epx, Epx) {
        let at: PointEpx = tool(program, radio);
        tap_at(program, at, t);
        frame(program, 1.0 / 60.0);
        let (_, root, ..) = seen(program);
        (root.w, root.h)
    };
    assert_eq!(turn(&mut program, PREVIEW.landscape, 3.5), (Epx(915.0), Epx(412.0)), "a phone on its side");
    assert_eq!(turn(&mut program, PREVIEW.tablet, 3.6), (Epx(1280.0), Epx(800.0)), "a tablet on its side too");
    let is_lit = |program: &mut Program<AppState>, radio: NodeId| in_preview(program, "ui/menu.gogo", |_, host| host.ui.is_checked(radio)).expect("the file has a preview");
    assert!(is_lit(&mut program, PREVIEW.landscape) && !is_lit(&mut program, PREVIEW.portrait), "lit as it is held");
    assert_eq!(turn(&mut program, PREVIEW.portrait, 3.9), (Epx(800.0), Epx(1280.0)), "upright again");
    assert_eq!(turn(&mut program, PREVIEW.phone, 3.95), (Epx(412.0), Epx(915.0)), "and a phone after it");
    // Fill: the pane's size again, and the way it is held greyed out.
    let fill: PointEpx = tool(&mut program, PREVIEW.fill);
    tap_at(&mut program, fill, 4.0);
    frame(&mut program, 1.0 / 60.0);
    let (pane, root, fit, _, is_phone) = seen(&mut program);
    assert_eq!((fit, root.w, root.h, is_phone), (None, pane.w, pane.h, false), "the pane's size and the window's screen");
    let is_greyed: bool = in_preview(&mut program, "ui/menu.gogo", |_, host| [PREVIEW.portrait, PREVIEW.landscape].iter().all(|radio| host.ui.runtime.has(*radio, turbodot::gogo::runtime::DISABLED))).expect("the file has a preview");
    assert!(is_greyed, "greyed out under Fill");
    assert_eq!(turn(&mut program, PREVIEW.landscape, 4.5), (pane.w, pane.h), "a press turns nothing");
}

/// "Layout" tries a page in one of gogo's size classes: its `when
/// screen.<class>` lines hold, whatever size is picked. Under Fill the page
/// fills its pane still; a phone or a tablet turns the way a screen of the
/// class is held, once: a size picked after it is held as the person left it.
/// "Layout: off" gives the page the class its size has.
///
/// Red when a class picked holds no line of its own, changes a size that is
/// picked (Fill's too), turns the next size, or stays after "off".
#[test]
fn layout_tries_a_page_in_a_size_class() {
    let folder: PathBuf = project("preview_layout");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let classes: [&str; 5] = ["portraitSmall", "portraitMedium", "portraitLarge", "landscapeSmall", "lotsOfSpace"];
    // A class is told by how high it makes the Label.
    let whens: String = classes.iter().enumerate().map(|(at, class)| format!("    when screen.{class} {{\n        hello.height = {}\n    }}\n", 30 + at)).collect();
    std::fs::write(folder.join("ui/menu.gogo"), format!("View menu {{\n    Label hello text=\"Hello\"\n{whens}}}\n")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    let path: &str = "ui/menu.gogo";
    // The class whose line holds, the page's size, and whether the toolbar
    // says that it lies on its side.
    let seen = |program: &mut Program<AppState>| -> (&str, (f32, f32), bool) {
        in_preview(program, path, |_, host| {
            let (mut class, mut size): (&str, (f32, f32)) = ("none", (0.0, 0.0));
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let (root, hello): (RectEpx, RectEpx) = (rect(host.ui, NodeId::new(0)), rect(host.ui, host.ui.page.find("hello").expect("the page has its Label")));
                size = (root.w.0, root.h.0);
                class = classes.get((hello.h.0 - 30.0) as usize).copied().unwrap_or("none");
            });
            (class, size, host.ui.is_checked(PREVIEW.landscape))
        })
        .expect("the file has a preview")
    };
    assert_eq!(previewed(&mut program, path, "hello"), (None, Some("Hello".to_string())));
    let (own, pane, _) = seen(&mut program);
    let room: RectEpx = in_preview(&mut program, path, |_, host| rect(host.ui, PREVIEW.pane)).expect("the file has a preview");
    assert_eq!(pane, (room.w.0, room.h.0), "it fills the pane");
    let rows = [PREVIEW.portrait_small, PREVIEW.portrait_medium, PREVIEW.portrait_large, PREVIEW.landscape_small, PREVIEW.lots_of_space];
    for (at, row) in rows.into_iter().enumerate() {
        pick_tool(&mut program, path, PREVIEW.laid_out_as, row, 2.0 + at as f64);
        assert_eq!(seen(&mut program), (classes[at], pane, false), "under Fill: the pane's size, and nothing turns");
    }
    // A size picked stays; the screen is held as one of the class.
    let press = |program: &mut Program<AppState>, tool: NodeId, t: f64| {
        let at: PointEpx = tool_at(program, path, tool);
        tap_at(program, at, t);
        frame(program, 1.0 / 60.0);
    };
    press(&mut program, PREVIEW.phone, 7.0);
    assert_eq!(seen(&mut program), ("lotsOfSpace", (412.0, 915.0), false), "a phone upright, with the lines of another class");
    pick_tool(&mut program, path, PREVIEW.laid_out_as, PREVIEW.landscape_small, 7.5);
    assert_eq!(seen(&mut program), ("landscapeSmall", (915.0, 412.0), true), "turned on its side");
    press(&mut program, PREVIEW.portrait, 8.0);
    press(&mut program, PREVIEW.tablet, 8.3);
    assert_eq!(seen(&mut program), ("landscapeSmall", (800.0, 1280.0), false), "upright, as the phone was left");
    press(&mut program, PREVIEW.phone, 8.6);
    press(&mut program, PREVIEW.landscape, 8.8);
    pick_tool(&mut program, path, PREVIEW.laid_out_as, PREVIEW.portrait_small, 9.0);
    assert_eq!(seen(&mut program), ("portraitSmall", (412.0, 915.0), false), "turned upright");
    pick_tool(&mut program, path, PREVIEW.laid_out_as, PREVIEW.its_size, 10.0);
    assert_eq!(seen(&mut program), ("portraitMedium", (412.0, 915.0), false), "off: the class a phone has");
    let fill: PointEpx = tool_at(&mut program, path, PREVIEW.fill);
    tap_at(&mut program, fill, 11.0);
    frame(&mut program, 1.0 / 60.0);
    let (class, size, _) = seen(&mut program);
    assert_eq!((class, size), (own, pane), "the pane's size and the window's class");
    // A class said for a page that fills its box changes no size.
    in_preview(&mut program, path, |_, host| host.ui.set_child_page_class(PREVIEW.page, Some(ScreenClass::PortraitSmall))).expect("the file has a preview");
    frame(&mut program, 1.0 / 60.0);
    let (class, size, _) = seen(&mut program);
    assert_eq!((class, size), ("portraitSmall", pane));
}

/// A page with a red screen and a green box wider than a phone's, one a
/// press finds.
const PAST_THE_SCREEN: &str = "View menu background=#FA1414 {\n    Label hello text=\"Red\"\n    Panel past width=900, height=60, background=#14FA14, interactive=true\n}\n";

/// Where the window shows two points of the box `past` of the page tried
/// in the preview of `path`: one on the phone's screen, one past its right
/// edge.
fn on_and_past_the_screen(program: &mut Program<AppState>, path: &str) -> (PointEpx, PointEpx) {
    in_preview(program, path, |_, host| {
        let mut points: Option<(PointEpx, PointEpx)> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let past: RectEpx = rect(host.ui, host.ui.page.find("past").expect("the page has its box"));
            let y: Epx = past.y + past.h / 2.0;
            points = Some((host.ui.to_window(PointEpx { x: past.x + Epx(200.0), y }), host.ui.to_window(PointEpx { x: past.x + Epx(440.0), y })));
        });
        points.expect("a page shows")
    })
    .expect("the file has a preview")
}

/// A page tried on a phone shows only what is on the phone's screen: a
/// box wider than the screen is found where the screen shows it, and not
/// past the screen's edge, by a press or by Pick.
///
/// Red when a box past the screen's edge can be pointed at.
#[test]
fn a_page_tried_on_a_phone_shows_only_its_screen() {
    let folder: PathBuf = project("preview_phone_screen");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), PAST_THE_SCREEN).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Red".to_string())));
    let phone: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.phone).center()).expect("the file has a preview");
    tap_at(&mut program, phone, 2.0);
    frame(&mut program, 1.0 / 60.0);
    let (on, past): (PointEpx, PointEpx) = on_and_past_the_screen(&mut program, "ui/menu.gogo");
    let found = |program: &mut Program<AppState>, at: PointEpx| -> (Option<String>, Option<String>) {
        in_preview(program, "ui/menu.gogo", |_, host| {
            let mut found: (Option<String>, Option<String>) = (None, None);
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let name = |node: Option<NodeId>| node.map(|node| host.ui.page.str(host.ui.page.nodes[node.index()].name).to_string());
                found = (name(host.ui.box_at(at)), name(host.ui.hit(at)));
            });
            found
        })
        .expect("the file has a preview")
    };
    assert_eq!(found(&mut program, on), (Some("past".to_string()), Some("past".to_string())), "on the screen, Pick and a press find the box");
    assert_eq!(found(&mut program, past), (None, None), "past the screen's edge, nothing is found");
}

/// A page tried on a phone is drawn smaller in its pane: its color fills
/// the phone's screen where the pane shows it, and the pane's sides past it
/// stay the pane's, also where a box of the page is wider than the screen.
///
/// Red when the page is drawn at its size, not in the pane's middle, or
/// past the screen's edge.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_page_tried_on_a_phone_is_drawn_smaller() {
    let folder: PathBuf = project("preview_phone_drawn");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), PAST_THE_SCREEN).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Red".to_string())));
    let phone: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.phone).center()).expect("the file has a preview");
    tap_at(&mut program, phone, 2.0);
    frame(&mut program, 1.0 / 60.0);
    let shown: RectEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| {
        let pane: RectEpx = rect(host.ui, PREVIEW.page);
        let mut fit: Option<turbodot::PageFit> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| fit = host.ui.fit());
        let fit: turbodot::PageFit = fit.expect("drawn smaller");
        RectEpx { x: pane.x + fit.offset.x, y: pane.y + fit.offset.y, w: Epx(412.0) * fit.scale, h: Epx(915.0) * fit.scale }
    })
    .expect("the file has a preview");
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    let px: f32 = program.px_per_epx().0;
    let is_red = |x: Epx, y: Epx| {
        let [red, green, blue, _] = picture.at((x.0 * px) as u32, (y.0 * px) as u32);
        red > 200 && green < 60 && blue < 60
    };
    let middle: Epx = shown.y + shown.h / 2.0;
    assert!(is_red(shown.x + Epx(4.0), middle) && is_red(shown.x + shown.w - Epx(4.0), shown.y + shown.h - Epx(4.0)), "the page's color, edge to edge of where it shows: {shown:?}");
    assert!(!is_red(shown.x - Epx(10.0), middle) && !is_red(shown.x + shown.w + Epx(10.0), middle), "the pane's own color at its sides: {shown:?}");
    let is_green = |at: PointEpx| {
        let [red, green, blue, _] = picture.at((at.x.0 * px) as u32, (at.y.0 * px) as u32);
        red < 60 && green > 200 && blue < 60
    };
    let (on, _): (PointEpx, PointEpx) = on_and_past_the_screen(&mut program, "ui/menu.gogo");
    assert!(is_green(on), "the wide box on the screen: {on:?}");
    let beside: PointEpx = PointEpx { x: shown.x + shown.w + Epx(10.0), y: on.y };
    assert!(!is_green(beside), "the wide box not past the screen's edge: {beside:?} beside {shown:?}");
}

/// The open list of "Layout" lies over the page under the toolbar. Run with
/// `--include-ignored` on a machine with a GPU; the picture is kept in
/// `target/pictures/preview_layout.png`.
///
/// Red when the page covers the list.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_list_of_layout_is_drawn_over_the_page() {
    let folder: PathBuf = project("preview_layout_drawn");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), PAST_THE_SCREEN).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    let path: &str = "ui/menu.gogo";
    assert_eq!(previewed(&mut program, path, "hello"), (None, Some("Red".to_string())));
    pick_tool(&mut program, path, PREVIEW.laid_out_as, PREVIEW.portrait_medium, 2.0);
    let closed: PointEpx = tool_at(&mut program, path, PREVIEW.laid_out_as);
    tap_at(&mut program, closed, 3.0);
    frame(&mut program, 1.0 / 60.0);
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    picture.save_png(&Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join("preview_layout.png")).expect("the picture is saved");
    let px: f32 = program.px_per_epx().0;
    let is_red = |x: Epx, y: Epx| {
        let [red, green, blue, _] = picture.at((x.0 * px) as u32, (y.0 * px) as u32);
        red > 200 && green < 60 && blue < 60
    };
    let page: RectEpx = in_preview(&mut program, path, |_, host| rect(host.ui, PREVIEW.page)).expect("the file has a preview");
    let list: RectEpx = in_preview(&mut program, path, |_, host| rect(host.ui, host.ui.page.find("laidOutAs#list").expect("the drop-down's list"))).expect("the file has a preview");
    assert!(list.h > Epx(100.0) && list.bottom() > page.y + Epx(100.0), "{list:?} over {page:?}");
    assert!(!is_red(list.x + Epx(3.0), list.bottom() - Epx(3.0)), "the list is over the page");
    assert!(is_red(page.x + page.w / 2.0, page.bottom() - Epx(60.0)), "the page shows under it");
}

/// The boxes of the page beside the open `.gogo` file at `path` that are
/// marked in orange, by their names, each with whether it is the line's or the
/// one picked, or the one under the mouse while Pick is on (a thinner line).
fn marked(program: &mut Program<AppState>, path: &str) -> Vec<(String, bool)> {
    in_preview(program, path, |_, host| {
        let mut marked: Vec<(String, bool)> = Vec::new();
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            marked = host.ui.marks().iter().filter(|(_, look)| look.line.0[0] == 0xFF).map(|(node, look)| (host.ui.page.str(host.ui.page.nodes[node.index()].name).to_string(), look.thickness == Epx(3.0))).collect();
        });
        marked
    })
    .expect("the file has a preview")
}

/// The boxes of the page beside the open `.gogo` file at `path` that are
/// marked in green, by their names, each with whether it has a tint, and
/// whether the pane says that there are none.
fn marked_for_input(program: &mut Program<AppState>, path: &str) -> (Vec<(String, bool)>, bool) {
    in_preview(program, path, |_, host| {
        let says_none: bool = rect(host.ui, PREVIEW.no_input).h > Epx::ZERO;
        let mut marked: Vec<(String, bool)> = Vec::new();
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            marked = host.ui.marks().iter().filter(|(_, look)| look.line.0[0] != 0xFF).map(|(node, look)| (host.ui.page.str(host.ui.page.nodes[node.index()].name).to_string(), look.tint.0[3] > 0)).collect();
        });
        (marked, says_none)
    })
    .expect("the file has a preview")
}

/// The middle of the tool `tool` of the preview beside the open `.gogo` file
/// at `path`.
fn tool_at(program: &mut Program<AppState>, path: &str, tool: impl NodeName) -> PointEpx {
    in_preview(program, path, |_, host| rect(host.ui, tool).center()).expect("the file has a preview")
}

/// Picks `row` of the drop-down `list` on the toolbar of the preview beside
/// the open `.gogo` file at `path`: a press opens the list, another is on the
/// row.
fn pick_tool(program: &mut Program<AppState>, path: &str, list: impl NodeName, row: impl NodeName, t: f64) {
    for (tool, t) in [(list.node(), t), (row.node(), t + 0.1)] {
        let at: PointEpx = tool_at(program, path, tool);
        tap_at(program, at, t);
        frame(program, 1.0 / 60.0);
    }
}

/// Where the window shows the box `node` of the page beside the open
/// `.gogo` file at `path`: its middle.
fn shown_at(program: &mut Program<AppState>, path: &str, node: &str) -> PointEpx {
    in_preview(program, path, |_, host| {
        let mut at: Option<PointEpx> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let box_of: NodeId = host.ui.page.find(node).unwrap_or_else(|| panic!("the page has `{node}`"));
            at = Some(host.ui.to_window(rect(host.ui, box_of).center()));
        });
        at.expect("a page shows")
    })
    .expect("the file has a preview")
}

/// The line, from 1, that the caret of the open file at `path` is on: it is lit,
/// and nothing on it is selected.
fn caret_line(program: &mut Program<AppState>, path: &str) -> Option<usize> {
    in_file(program, path, |_, host| {
        assert_eq!(host.ui.runtime.selected_places(FILE.code), None, "a line is lit, not selected");
        let text: &str = host.ui.runtime.source_of(FILE.code)?;
        Some(text[..host.ui.runtime.selection_start(FILE.code)?.0].matches('\n').count() + 1)
    })
}

const GO_TO: storvald::ui::go_to_page::Names = storvald::ui::go_to_page::NAMES;

/// The page of the Ctrl+P box over the project's page. `None`: the box does not
/// show.
fn go_to_box(program: &Program<AppState>) -> Option<&PageUi> {
    program.child_page_ui_in(&[shown_box(program), PROJECT.go_to.node()])
}

/// Ctrl+P with the keyboard in a file's text shows a box over the project
/// whose field takes the keys. With no letters typed it lists the files
/// opened, the last one first. Typed letters list the files whose path has
/// them in their order, those with all of them in their own name first;
/// what git ignores is not listed. The first is picked; Down and Up pick
/// another while the field keeps the keys. Enter opens the one picked,
/// letters typed or not, and the tree selects it; Esc closes the box.
///
/// Red when Ctrl+P from a file's text does nothing, the field does not
/// take the keys, the files opened last do not come first, a file with
/// the letters in its folders comes before one with them in its name, a
/// file git ignores is listed, Down and Up pick nothing, or Enter opens
/// another file than the one picked, or nothing when no letter is typed.
#[test]
fn ctrl_p_opens_a_file_by_letters_of_its_name() {
    let folder: PathBuf = project("go_to");
    std::fs::create_dir_all(folder.join("planets")).expect("the folder can be made");
    std::fs::write(folder.join("planets/moon.txt"), "Moon").expect("written");
    // The letters close together, in its folder's name only.
    std::fs::create_dir_all(folder.join("pln")).expect("the folder can be made");
    std::fs::write(folder.join("pln/a.txt"), "A").expect("written");
    std::fs::create_dir_all(folder.join("target")).expect("the folder can be made");
    std::fs::write(folder.join("target/plan_old.md"), "Old").expect("written");
    std::fs::write(folder.join(".gitignore"), "target/\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    read_to_the_end(&mut program);
    open(&mut program, "readme.md");
    open(&mut program, "src/main.rs");
    read_file_to_the_end(&mut program, "src/main.rs");
    let path_of = |key: &ItemKey| if let ItemKey::Str(key) = key { project_and_path(key, Path::new("")).1.to_string() } else { String::new() };
    let listed = |program: &mut Program<AppState>| -> (bool, Vec<String>) {
        let Some(ui) = go_to_box(program) else { return (false, Vec::new()) };
        (true, ui.rows(GO_TO.rows).into_iter().filter_map(|row| ui.row_key(row).map(path_of)).collect())
    };
    // A press in the text of the file open: the keyboard is there.
    let text: PointEpx = in_file(&mut program, "src/main.rs", |_, host| rect(host.ui, FILE.code).center());
    tap_at(&mut program, text, 2.0);
    program.key(Key::Char('p'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(listed(&mut program), (true, vec!["src/main.rs".to_string(), "readme.md".to_string()]), "the files opened, the last first");
    // No letters: Down picks the second file opened last, Enter opens it.
    for key in [Key::Down, Key::Enter] {
        program.key(key, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
    }
    frame(&mut program, 1.0 / 60.0);
    assert!(!listed(&mut program).0, "no letters: Enter opens too");
    assert_eq!(shown_file(&program).map(|(path, _)| path), Some("readme.md".to_string()), "the file picked with no letters opens");
    program.key(Key::Char('p'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    for letter in "PLN".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(listed(&mut program).1, ["docs/plan.md", "pln/a.txt", "planets/moon.txt"], "its name's letters first, then the letters closest; no file git ignores");
    let picked = |program: &mut Program<AppState>| go_to_box(program).expect("the box").selected_keys(GO_TO.files).iter().map(path_of).collect::<Vec<String>>();
    assert_eq!(picked(&mut program), ["docs/plan.md"], "the first picked");
    for key in [Key::Down, Key::Down, Key::Up] {
        program.key(key, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
    }
    assert_eq!(picked(&mut program), ["pln/a.txt"], "Down, Down, Up: the second");
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    frame(&mut program, 1.0 / 60.0);
    assert!(!listed(&mut program).0, "the box closes");
    assert_eq!(shown_file(&program).map(|(path, _)| path), Some("pln/a.txt".to_string()), "the file picked opens");
    let selected: Vec<ItemKey> = tree_ui(&program).runtime.selected_keys(&tree_ui(&program).page, TREE.lists.node());
    assert_eq!(selected, [file_key("pln/a.txt")], "the tree selects it");
    program.key(Key::Char('p'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    assert!(listed(&mut program).0);
    assert!(program.back(), "Esc is the box's");
    frame(&mut program, 1.0 / 60.0);
    assert!(!listed(&mut program).0, "Esc closes the box");
}

/// A `.gogo` file's text shows its words in their colors, and every text
/// file its lines' numbers.
///
/// Red when a `.gogo` file reads as plain text, or a text has no numbers.
#[test]
fn a_gogo_files_text_has_colors_and_line_numbers() {
    let folder: PathBuf = project("colors");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Hello\"\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    read_file_to_the_end(&mut program, "ui/menu.gogo");
    frame(&mut program, 1.0 / 60.0);
    let (colored, numbers): (Vec<String>, Vec<String>) = in_file(&mut program, "ui/menu.gogo", |_, host| {
        let mut colored: Vec<String> = Vec::new();
        let mut numbers: Vec<String> = Vec::new();
        for draw in &host.ui.draws {
            let Draw::RichText { rich, .. } = draw else { continue };
            let shown = host.ui.page.rich(*rich);
            if shown.text().chars().all(|letter| letter.is_ascii_digit()) {
                numbers.push(shown.text().to_string());
            }
            colored.extend(shown.spans().filter(|(_, format)| shown.format(*format).color.is_some()).map(|(range, _)| shown.text()[range].to_string()));
        }
        (colored, numbers)
    });
    assert!(colored.iter().any(|word| word == "View") && colored.iter().any(|word| word == "Label") && colored.iter().any(|word| word == "text"), "its words in their colors: {colored:?}");
    assert!(["1", "2", "3"].iter().all(|number| numbers.iter().any(|shown| shown == number)), "its lines' numbers: {numbers:?}");
    // Its find bar lies over its text alone: the page beside it stays
    // where it was.
    let preview_top: Epx = in_file(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, FILE.preview).y);
    let text: PointEpx = in_file(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, FILE.code).center());
    tap_at(&mut program, text, 2.0);
    program.key(Key::Char('f'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    let (bar, split, preview): (RectEpx, RectEpx, RectEpx) = in_file(&mut program, "ui/menu.gogo", |_, host| (rect(host.ui, FILE.find.root), rect(host.ui, FILE.split), rect(host.ui, FILE.preview)));
    assert!(bar.h > Epx::ZERO && bar.right() <= split.x && preview.y == preview_top, "over the text alone: {bar:?} {split:?} {preview:?}");
}

/// Ctrl+F over a file's text shows the find bar, and its field takes the
/// keyboard. Typed words are looked for with no notice of capitals: every
/// place is lit, the first is selected, and the bar says which of how
/// many it is.
/// Enter (at every press), Down and the bar's Down button go on;
/// Shift+Enter, Up and the bar's Up button go back; round at the ends.
/// The field keeps the keyboard. Esc closes the bar at once, with a place
/// selected. Words selected in the text fill the field at the next
/// Ctrl+F.
///
/// Red when Ctrl+F in a text that has the keyboard does nothing, the
/// field does not take the keys, a place is not lit, selected or counted,
/// Enter (the first or a second on the same words), Shift+Enter, an arrow
/// or a button does not move, an arrow takes the keyboard out of the
/// field, Esc leaves the bar or the places lit.
#[test]
fn ctrl_f_finds_words_in_a_files_text() {
    let folder: PathBuf = project("find_words");
    std::fs::write(folder.join("notes.txt"), "One two\nthree one\nONE four\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "notes.txt");
    read_file_to_the_end(&mut program, "notes.txt");
    let ctrl_f = |program: &mut Program<AppState>| {
        program.key(Key::Char('f'), Mods { ctrl: true, ..Mods::NONE });
        frame(program, 1.0 / 60.0);
    };
    let look = |program: &mut Program<AppState>| -> (bool, String, String) {
        in_file(program, "notes.txt", |_, host| {
            let is_shown: bool = rect(host.ui, FILE.find.root).h > Epx::ZERO;
            let count: String = host.ui.text_of(FILE.find.count.node()).unwrap_or_default().to_string();
            let selected: String = host.ui.runtime.selected_source(FILE.code).unwrap_or_default().to_string();
            (is_shown, count, selected)
        })
    };
    // A press in the text: it has the keyboard.
    let text: PointEpx = in_file(&mut program, "notes.txt", |_, host| rect(host.ui, FILE.code).center());
    tap_at(&mut program, text, 2.0);
    ctrl_f(&mut program);
    assert!(look(&mut program).0, "Ctrl+F shows the bar");
    for letter in "one".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(look(&mut program), (true, "1 of 3".to_string(), "One".to_string()), "typed: the first place");
    // Lit: in the text's color at an eighth, a quarter's half (the
    // selection's).
    let lit = |program: &mut Program<AppState>| -> usize {
        in_file(program, "notes.txt", |_, host| {
            let code: RectEpx = rect(host.ui, FILE.code);
            host.ui.draws.iter().filter(|draw| matches!(draw, Draw::Quad { rect, color, .. } if color.0[3] == 32 && rect.x >= code.x && rect.right() <= code.right())).count()
        })
    };
    assert_eq!(lit(&mut program), 3, "every place lit");
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(look(&mut program), (true, "2 of 3".to_string(), "one".to_string()), "Enter: the next");
    let press = |program: &mut Program<AppState>, key: Key, mods: Mods| -> String {
        program.key(key, mods);
        frame(program, 1.0 / 60.0);
        look(program).1
    };
    assert_eq!(press(&mut program, Key::Enter, Mods::NONE), "3 of 3", "Enter again, on the same words: the next");
    assert_eq!(press(&mut program, Key::Enter, Mods::SHIFT), "2 of 3", "Shift+Enter: the one before");
    assert_eq!(press(&mut program, Key::Down, Mods::NONE), "3 of 3", "Down: the next");
    assert_eq!(press(&mut program, Key::Up, Mods::NONE), "2 of 3", "Up: the one before");
    let focused: Option<NodeId> = in_file(&mut program, "notes.txt", |_, host| host.ui.input.focused());
    assert_eq!(focused, Some(FILE.find.text.node()), "the field keeps the keyboard");
    let button = |program: &mut Program<AppState>, node: NodeId| in_file(program, "notes.txt", |_, host| rect(host.ui, node).center());
    let back: PointEpx = button(&mut program, FILE.find.back.node());
    tap_at(&mut program, back, 3.0);
    assert_eq!(look(&mut program).1, "1 of 3", "Up: the one before");
    tap_at(&mut program, back, 3.5);
    assert_eq!(look(&mut program), (true, "3 of 3".to_string(), "ONE".to_string()), "round at the start");
    let next: PointEpx = button(&mut program, FILE.find.next.node());
    tap_at(&mut program, next, 4.0);
    assert_eq!(look(&mut program).1, "1 of 3", "round at the end");
    assert!(program.back(), "Esc is the bar's");
    frame(&mut program, 1.0 / 60.0);
    assert!(!look(&mut program).0, "Esc closes the bar");
    assert_eq!(lit(&mut program), 0, "and nothing stays lit");
    // The words selected now, "One", fill the field.
    in_file(&mut program, "notes.txt", |_, host| host.ui.set_text(FILE.find.text.node(), "four"));
    ctrl_f(&mut program);
    let words: String = in_file(&mut program, "notes.txt", |_, host| host.ui.text_of(FILE.find.text.node()).unwrap_or_default().to_string());
    assert_eq!(words, "One", "the selected words");
    assert_eq!(look(&mut program).1, "1 of 3");
}

/// Ctrl+F finds in the file whose tab shows: after a search in one file
/// (its bar's Down button pressed), Esc, and a click on another file's
/// tab, Ctrl+F opens that file's find bar, and the first file's stays
/// closed.
///
/// Red when the file whose tab was left keeps the keyboard on that button
/// and Ctrl+F goes to it (the user's "search in first file pops up
/// instead"), or the tab clicked keeps the keyboard and Ctrl+F opens
/// nothing.
#[test]
fn ctrl_f_finds_in_the_file_whose_tab_shows() {
    let folder: PathBuf = project("find_in_tab");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/first.gogo"), "View first {\n    Label a text=\"one\"\n}\n").expect("written");
    std::fs::write(folder.join("ui/second.gogo"), "View second {\n    Label b text=\"one\"\n}\n").expect("written");
    // Two tabs of their own, as a session left them.
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["ui/first.gogo","ui/second.gogo"]}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data.clone()), ..Start::default() }).expect("the pages can be shown");
    frame(&mut program, 0.0);
    rest(&mut program);
    let ctrl_f = |program: &mut Program<AppState>| {
        program.key(Key::Char('f'), Mods { ctrl: true, ..Mods::NONE });
        frame(program, 1.0 / 60.0);
    };
    // A file whose tab was never shown has no page yet: no find bar.
    let is_finding = |program: &mut Program<AppState>, path: &str| -> bool { has_page(program, path) && in_file(program, path, |file, _| file.is_finding()) };
    let finding = |program: &mut Program<AppState>| -> (bool, bool) { (is_finding(program, "ui/first.gogo"), is_finding(program, "ui/second.gogo")) };
    // The first file: its tab, a press in its text, a search, Esc.
    let first: PointEpx = tab_of(&program, "first.gogo");
    tap_at(&mut program, first, 2.0);
    rest(&mut program);
    read_file_to_the_end(&mut program, "ui/first.gogo");
    let text: PointEpx = in_file(&mut program, "ui/first.gogo", |_, host| rect(host.ui, FILE.code).center());
    tap_at(&mut program, text, 2.5);
    ctrl_f(&mut program);
    for letter in "one".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(finding(&mut program), (true, false), "Ctrl+F in the first file");
    // The bar's Down button: a press parks the keyboard on it.
    let down: PointEpx = in_file(&mut program, "ui/first.gogo", |_, host| rect(host.ui, FILE.find.next.node()).center());
    tap_at(&mut program, down, 3.0);
    let focused: Option<NodeId> = in_file(&mut program, "ui/first.gogo", |_, host| host.ui.input.focused());
    assert_eq!(focused, Some(FILE.find.next.node()), "the button has the keyboard");
    assert!(program.back(), "Esc is the bar's");
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(finding(&mut program), (false, false), "Esc closes it");
    // The second file's tab, then Ctrl+F.
    let second: PointEpx = tab_of(&program, "second.gogo");
    tap_at(&mut program, second, 4.0);
    rest(&mut program);
    assert_eq!(shown_path(&program), Some("ui/second.gogo".to_string()));
    // Its page takes the keyboard once its text shows.
    read_file_to_the_end(&mut program, "ui/second.gogo");
    ctrl_f(&mut program);
    assert_eq!(finding(&mut program), (false, true), "Ctrl+F in the file whose tab shows");
    let shown: RectEpx = in_file(&mut program, "ui/second.gogo", |_, host| rect(host.ui, FILE.find.root));
    assert!(shown.h > Epx::ZERO, "its bar shows: {shown:?}");
}

/// The first click with Pick on a widget goes to the line that places it
/// (`Tile colorize …`), and clicks again to the lines of its own boxes, then
/// to the boxes around it. A caret on that line outlines the widget.
///
/// Red when the line that places a widget is not the first picked, comes
/// twice, or outlines nothing.
#[test]
fn a_click_again_reaches_the_line_that_places_a_widget() {
    let folder: PathBuf = project("pick_widget_line");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text: &str = "widget Tile $label=\"\" {\n    Panel padding=6, width=120, height=60 {\n        Label caption text=$label, width=fill, height=fill\n    }\n}\nView menu {\n    Column list {\n        Tile colorize label=\"Colorize\"\n    }\n}\n";
    std::fs::write(folder.join("ui/menu.gogo"), text).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "colorize").0, None);
    in_file(&mut program, "ui/menu.gogo", |file, host| file.show_at(host, 8));
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked(&mut program, "ui/menu.gogo"), vec![("colorize".to_string(), true)], "the line that places the widget outlines it");
    let pick: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.pick).center()).expect("the file has a preview");
    tap_at(&mut program, pick, 2.0);
    let tile: PointEpx = shown_at(&mut program, "ui/menu.gogo", "colorize");
    for (step, line) in [8, 3, 2, 7, 6, 8].into_iter().enumerate() {
        program.mouse_button(Buttons::PRIMARY, true, tile, 3.0 + step as f64, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, tile, 3.05 + step as f64, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
        assert_eq!(caret_line(&mut program, "ui/menu.gogo"), Some(line), "click {step}");
    }
}

/// The caret's line in a `.gogo` file's text outlines each box it makes in
/// the page beside it. With Pick on, the box under the mouse has an
/// outline of its own, and a click goes to the line that wrote it, here
/// or in the widget's file it comes from, which opens; Pick stays on until
/// it is turned off, which takes every outline away until the selection in
/// the text moves. A save with a mistake takes them away too.
///
/// Red when a line outlines no box, a pick goes to no line, a widget's
/// box opens no file, Pick turns off by itself, or an outline stays after
/// Pick is turned off, or over a page whose lines no longer match.
#[test]
fn a_line_and_its_boxes_point_at_each_other() {
    let folder: PathBuf = project("pick");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    // Small text. Needed so all three labels stay in view over readout of a
    // picked box (200 epx tall): a click at a label out of view lands on that
    // readout and picks nothing.
    std::fs::write(folder.join("ui/card.gogo"), "widget Card {\n    Column {\n        Label caption text=\"Card\", font_size=20\n    }\n}\n").expect("written");
    std::fs::write(folder.join("ui/menu.gogo"), "uses \"card.gogo\"\nView menu {\n    Column width=fill {\n        Label hello text=\"Hello\", font_size=20\n        Label bye text=\"Bye\", font_size=20\n        Card first\n    }\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    // Kept open: the widget's file opens in a tab of its own.
    tap_file(&mut program, "ui", 1.5);
    read_to_the_end(&mut program);
    double_tap_file(&mut program, "ui/menu.gogo", 1.6);
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    in_file(&mut program, "ui/menu.gogo", |file, host| file.show_at(host, 4));
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked(&mut program, "ui/menu.gogo"), vec![("hello".to_string(), true)], "line 4's box, in the frame that selected it");
    // Pick: the box under the mouse, then a click on it.
    let pick: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.pick).center()).expect("the file has a preview");
    tap_at(&mut program, pick, 2.0);
    let bye: PointEpx = shown_at(&mut program, "ui/menu.gogo", "bye");
    program.mouse_moved(bye, 2.5, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked(&mut program, "ui/menu.gogo"), vec![("hello".to_string(), true), ("bye".to_string(), false)], "the box under the mouse");
    program.mouse_button(Buttons::PRIMARY, true, bye, 3.0, Mods::NONE);
    program.mouse_button(Buttons::PRIMARY, false, bye, 3.05, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(caret_line(&mut program, "ui/menu.gogo"), Some(5), "the line that wrote it");
    assert_eq!(marked(&mut program, "ui/menu.gogo"), vec![("bye".to_string(), true)], "the line's box is the box picked: marked once");
    let is_picking = |program: &mut Program<AppState>| in_preview(program, "ui/menu.gogo", |_, host| host.ui.is_checked(PREVIEW.pick)).expect("the file has a preview");
    assert!(is_picking(&mut program), "Pick stays on after a pick");
    // A widget of another file: the line that places it, and at a click again
    // its own box, whose file opens at its line.
    let card: PointEpx = shown_at(&mut program, "ui/menu.gogo", "first/caption");
    program.mouse_button(Buttons::PRIMARY, true, card, 4.5, Mods::NONE);
    program.mouse_button(Buttons::PRIMARY, false, card, 4.55, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!((shown_path(&program).as_deref(), caret_line(&mut program, "ui/menu.gogo")), (Some("ui/menu.gogo"), Some(6)), "`Card first`");
    program.mouse_button(Buttons::PRIMARY, true, card, 5.0, Mods::NONE);
    program.mouse_button(Buttons::PRIMARY, false, card, 5.05, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    frame(&mut program, 1.0 / 60.0);
    read_file_to_the_end(&mut program, "ui/card.gogo");
    assert_eq!(shown_path(&program).as_deref(), Some("ui/card.gogo"));
    assert_eq!(caret_line(&mut program, "ui/card.gogo"), Some(3), "the widget's line");
    // A save with a mistake: the page from before shows, with no outline.
    tap_file(&mut program, "ui/menu.gogo", 6.0);
    frame(&mut program, 1.0 / 60.0);
    tap_at(&mut program, pick, 6.5);
    assert!(!is_picking(&mut program), "turned off by hand");
    assert_eq!(marked(&mut program, "ui/menu.gogo"), Vec::new(), "the page as it is");
    in_file(&mut program, "ui/menu.gogo", |file, host| file.show_at(host, 4));
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked(&mut program, "ui/menu.gogo"), vec![("hello".to_string(), true)], "the line's again, and no box picked");
    std::fs::write(folder.join("ui/menu.gogo"), "uses \"card.gogo\"\nView menu {\n    Labl hello\n}\n").expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    let problem: Option<String> = previewed(&mut program, "ui/menu.gogo", "hello").0;
    assert!(problem.is_some(), "the mistake shows");
    assert_eq!(marked(&mut program, "ui/menu.gogo"), Vec::new(), "its lines no longer match");
}

/// A page whose boxes are in a Scroll, in widgets of this file and of
/// another, in a Button, and held by a widget.
const POINTED_AT: &str = r#"uses "card.gogo"
widget Chip $text="" {
    Label text=$text, width=60, height=20
}
widget Tile $label="" {
    Panel padding=6, width=160, height=60 {
        Button press width=fill, height=fill {
            Chip inside text=$label
        }
    }
}
View menu {
    Scroll all width=fill, height=fill {
        Column list {
            Label heading text="Heading", width=200, height=40
            Tile sculpt label="Sculpt"
            Button save width=160, height=40 {
                Label saveText text="Save", width=60, height=20
            }
            Card first {
                Label held text="Held", width=100, height=30
            }
            Layers stack width=200, height=60 {
                Panel touched width=fill, height=fill, interactive=true
                Label over text="Over", width=60, height=20
            }
        }
    }
    Layers overlay {
        Panel corner halign=right, valign=bottom, background=#203040, width=20, height=20
    }
}
"#;

/// The project `name` with `POINTED_AT` open in `ui/menu.gogo`.
fn pointed_at(name: &str) -> Program<AppState> {
    let folder: PathBuf = project(name);
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/card.gogo"), "widget Card {\n    Column {\n        Label caption text=\"Card\", width=100, height=30\n        slot\n    }\n}\n").expect("written");
    std::fs::write(folder.join("ui/menu.gogo"), POINTED_AT).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    // The page is as high as the window: no docs under it.
    in_file(&mut program, "ui/menu.gogo", |_, host| {
        let look: PreviewLook = PreviewLook { shows_docs: false, ..host.app.settings.preview.clone() };
        let _ = host.app.set_preview_look(look);
    });
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "heading"), (None, Some("Heading".to_string())));
    program
}

/// The first click with Pick goes to the line a person means
/// (docs/todo-gogo-tools.md/GT62): of a widget the line of this file's View
/// that places it, also for a widget in a widget and one of another file; of a
/// Button's label the Button; of any other box its own line. What the mouse is
/// over has the outline of what that click picks. A click again goes on from
/// the top box down.
///
/// Red when a click lands in a widget's body, on a label in a Button, on the
/// Scroll that holds a text, on a widget that only holds the box, on what
/// lies under a text and takes its press, or on a `Layers` that lies over the
/// whole page and shows nothing there.
#[test]
fn the_first_click_picks_what_a_person_means() {
    let mut program: Program<AppState> = pointed_at("first_pick");
    let pick: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.pick).center()).expect("the file has a preview");
    tap_at(&mut program, pick, 2.0);
    let click = |program: &mut Program<AppState>, at: PointEpx, t: f64| -> Option<usize> {
        program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, at, t + 0.05, Mods::NONE);
        frame(program, 1.0 / 60.0);
        caret_line(program, "ui/menu.gogo")
    };
    let cases = [("heading", "heading", 15, "a text in a Scroll"), ("sculpt/inside", "sculpt", 16, "a widget in a widget"), ("saveText", "save", 17, "a Button's label"), ("first/caption", "first", 20, "a widget of another file"), ("held", "held", 21, "a box a widget holds"), ("over", "over", 25, "a text that lies over what takes the press")];
    for (step, (over, outlined, line, what)) in cases.into_iter().enumerate() {
        let t: f64 = 3.0 + step as f64;
        let at: PointEpx = shown_at(&mut program, "ui/menu.gogo", over);
        program.mouse_moved(at, t, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
        assert!(marked(&mut program, "ui/menu.gogo").contains(&(outlined.to_string(), false)), "{what}: {:?}", marked(&mut program, "ui/menu.gogo"));
        assert_eq!(click(&mut program, at, t + 0.5), Some(line), "{what}");
    }
    let save: PointEpx = shown_at(&mut program, "ui/menu.gogo", "saveText");
    let round: Vec<Option<usize>> = (0..6).map(|step| click(&mut program, save, 10.0 + f64::from(step))).collect();
    assert_eq!(round, [17, 29, 18, 14, 13, 12].map(Some), "the Button, then each box there from the top one down: the layer over the page, the Button's label, what holds it");
    assert_eq!(click(&mut program, save, 17.0), Some(17), "the Button again");
}

/// Ctrl held with the mouse over the page is Pick for that long: at once, but
/// after a moment for a person who types with the mouse lying there. A click
/// picks, with no readout. Let go, Pick is off: what was picked loses its
/// outlines, and with nothing picked the line's outline stays as it was.
///
/// Red when Ctrl waits with the mouse at rest, each Ctrl+Z blinks,
/// Ctrl over the text turns Pick on, Pick stays on once it is let go or the
/// mouse is gone, or it turns off the Pick that its button turned on.
#[test]
fn ctrl_over_the_page_is_pick() {
    let mut program: Program<AppState> = pointed_at("ctrl_pick");
    let is_picking = |program: &mut Program<AppState>| in_preview(program, "ui/menu.gogo", |_, host| host.ui.is_checked(PREVIEW.pick)).expect("the file has a preview");
    let heading: PointEpx = shown_at(&mut program, "ui/menu.gogo", "heading");
    let sculpt: PointEpx = shown_at(&mut program, "ui/menu.gogo", "sculpt");
    in_file(&mut program, "ui/menu.gogo", |file, host| file.show_at(host, 15));
    frame(&mut program, 1.0 / 60.0);
    let of_line = || vec![("heading".to_string(), true)];
    assert_eq!(marked(&mut program, "ui/menu.gogo"), of_line());
    // The mouse at rest: in the same frame.
    program.mouse_moved(sculpt, 2.0, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    program.set_mods(Mods::CTRL);
    frame(&mut program, 1.0 / 60.0);
    assert!(is_picking(&mut program), "at once");
    program.set_mods(Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    // It lies where it lay as the person typed: a key with Ctrl is let go
    // before Pick is on.
    in_file(&mut program, "ui/menu.gogo", |file, host| file.take_keyboard(host));
    program.key(Key::Char(' '), Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    program.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "heading").1.as_deref(), Some("Heading"));
    program.set_mods(Mods::CTRL);
    for _ in 0..6 {
        assert!(frame(&mut program, 1.0 / 60.0), "more frames are asked for");
        assert!(!is_picking(&mut program), "Ctrl+Z");
    }
    program.set_mods(Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    program.set_mods(Mods::CTRL);
    for _ in 0..14 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert!(is_picking(&mut program), "held for a moment");
    assert_eq!(marked(&mut program, "ui/menu.gogo"), vec![("heading".to_string(), true), ("sculpt".to_string(), false)], "the box under the mouse at rest");
    program.set_mods(Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!((is_picking(&mut program), marked(&mut program, "ui/menu.gogo")), (false, of_line()), "let go with nothing picked");
    // Moved since the typing: at once again. A click picks.
    program.mouse_moved(sculpt + PointEpx { x: Epx(1.0), y: Epx::ZERO }, 3.0, Mods::NONE);
    program.set_mods(Mods::CTRL);
    frame(&mut program, 1.0 / 60.0);
    assert!(is_picking(&mut program), "the mouse moved");
    program.mouse_button(Buttons::PRIMARY, true, sculpt, 3.5, Mods::CTRL);
    program.mouse_button(Buttons::PRIMARY, false, sculpt, 3.55, Mods::CTRL);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(caret_line(&mut program, "ui/menu.gogo"), Some(16));
    assert_eq!((marked(&mut program, "ui/menu.gogo"), why_shown(&mut program, "ui/menu.gogo")), (vec![("sculpt".to_string(), true)], None), "picked, and the page stays where it is");
    program.set_mods(Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!((is_picking(&mut program), marked(&mut program, "ui/menu.gogo")), (false, Vec::new()), "let go");
    // Over the text, and with the mouse or the keyboard gone to another window.
    let text: PointEpx = in_file(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, FILE.code).center());
    let holds = |program: &mut Program<AppState>, at: PointEpx| -> bool {
        program.set_mods(Mods::CTRL);
        for step in 0..20 {
            program.mouse_moved(at + PointEpx { x: Epx((step % 2) as f32), y: Epx::ZERO }, 4.0, Mods::CTRL);
            frame(program, 1.0 / 60.0);
        }
        is_picking(program)
    };
    assert!(!holds(&mut program, text), "over the text Ctrl is the text's");
    assert!(holds(&mut program, heading));
    program.unhover();
    frame(&mut program, 1.0 / 60.0);
    assert!(!is_picking(&mut program), "the mouse left the window");
    assert!(holds(&mut program, heading));
    program.set_window_focused(false);
    frame(&mut program, 1.0 / 60.0);
    assert!(!is_picking(&mut program), "another window has the keyboard");
    // Turned on by its button, it stays.
    let pick: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.pick).center()).expect("the file has a preview");
    tap_at(&mut program, pick, 6.0);
    assert!(holds(&mut program, heading));
    program.set_mods(Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert!(is_picking(&mut program), "its button's");
}

/// Ctrl and the wheel zoom the page as a picture: it is drawn larger and keeps
/// its layout, and what is under the mouse stays there. A press lands on the
/// box drawn under it, and no part of the page out of the pane takes one. It
/// pans with the wheel where nothing in it scrolls and with the mouse's middle
/// button. Ctrl+0 shows it as before.
///
/// Red when the page is laid out anew at each zoom, when it takes presses over
/// the toolbar, or when it cannot be moved.
#[test]
fn a_page_zooms_as_a_picture() {
    let folder: PathBuf = project("preview_zoom");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let path: &str = "ui/menu.gogo";
    let source: &str = "View menu background=#203040 {\n    Column width=fill, height=fill {\n        Label hello text=\"Hello\"\n        gap fill\n        Button bottom text=\"Bottom\", toggle=true, width=fill, height=100\n    }\n}\n";
    std::fs::write(folder.join(path), source).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, path);
    assert_eq!(previewed(&mut program, path, "hello"), (None, Some("Hello".to_string())));
    let rest = |program: &mut Program<AppState>| (0..20).for_each(|_| _ = frame(program, 1.0 / 60.0));
    // The page's own size, how it shows, and what the window shows at `at`, from
    // the page's corner.
    let seen = |program: &mut Program<AppState>, at: PointEpx| -> (SizeEpx, Option<turbodot::PageFit>, PointEpx) {
        let mut seen: Option<(SizeEpx, Option<turbodot::PageFit>, PointEpx)> = None;
        in_preview(program, path, |_, host| host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let root: RectEpx = rect(host.ui, NodeId::new(0));
            seen = Some((SizeEpx { w: root.w, h: root.h }, host.ui.fit(), host.ui.to_page(at) - root.origin()));
        }));
        seen.expect("a page shows")
    };
    let pane: RectEpx = in_preview(&mut program, path, |_, host| rect(host.ui, PREVIEW.pane)).expect("the file has a preview");
    let at: PointEpx = PointEpx { x: pane.x + pane.w * 0.75, y: pane.bottom() - Epx(40.0) };
    let (size, fit, on_page) = seen(&mut program, at);
    assert_eq!((size, fit), (SizeEpx { w: pane.w, h: pane.h }, None), "as large as its pane");
    program.app_mut().set_zoom_wheel_step(turbodot::WheelStep::of_percent(10)).expect("kept");
    for _ in 0..4 {
        assert!(program.wheel(at, 1.0, Mods::CTRL));
        rest(&mut program);
    }
    let (zoomed, fit, now) = seen(&mut program, at);
    let level: f32 = 1.1_f32.powi(4);
    assert!((zoomed.w - size.w).0.abs() < 0.01 && (zoomed.h - size.h).0.abs() < 0.01, "its layout stays: {zoomed:?} for {size:?}");
    assert!((fit.expect("drawn larger").scale - level).abs() < 0.005, "{fit:?}");
    assert!((now.x - on_page.x).0.abs() < 1.5 && (now.y - on_page.y).0.abs() < 1.5, "{now:?} is under the mouse, {on_page:?} was");
    let is_on = |program: &mut Program<AppState>| {
        let mut is_on: bool = false;
        in_preview(program, path, |_, host| host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| is_on = host.ui.is_checked(host.ui.page.find("bottom").expect("its Button"))));
        is_on
    };
    program.set_mods(Mods::NONE);
    tap_at(&mut program, at, 5.0);
    assert!(is_on(&mut program), "a press lands on what is drawn there");

    // The middle button moves it as a hand does; the wheel moves it too, over
    // the Button, which has no use for it.
    let to: PointEpx = at + PointEpx { x: Epx(60.0), y: Epx(30.0) };
    program.mouse_button(Buttons::MIDDLE, true, at, 6.0, Mods::NONE);
    program.mouse_moved(to, 6.1, Mods::NONE);
    program.mouse_button(Buttons::MIDDLE, false, to, 6.2, Mods::NONE);
    rest(&mut program);
    let (.., dragged) = seen(&mut program, to);
    assert!((dragged.x - now.x).0.abs() < 1.5 && (dragged.y - now.y).0.abs() < 1.5, "{dragged:?} went with the mouse from {now:?}");
    let (.., before) = seen(&mut program, at);
    program.wheel(at, -0.5, Mods::NONE);
    rest(&mut program);
    let (.., after) = seen(&mut program, at);
    assert!(((after.y - before.y).0 - 24.0 / level).abs() < 1.5 && (after.x - before.x).0.abs() < 0.1, "{after:?} for {before:?}");
    // What is scrolled out of the pane takes no press: the toolbar over it does.
    let pick: PointEpx = tool_at(&mut program, path, PREVIEW.pick);
    tap_at(&mut program, pick, 7.0);
    assert!(in_preview(&mut program, path, |_, host| host.ui.is_checked(PREVIEW.pick)).expect("the file has a preview"), "the tool took it");
    // With Pick on the wheel moves it too.
    let (.., before) = seen(&mut program, at);
    program.wheel(at, 0.5, Mods::NONE);
    rest(&mut program);
    assert!(seen(&mut program, at).2.y < before.y, "Pick on");
    tap_at(&mut program, pick, 8.0);

    program.hover(at);
    program.key(Key::Char('0'), Mods::CTRL);
    rest(&mut program);
    assert_eq!((seen(&mut program, at).0, seen(&mut program, at).1), (size, None), "as before");
    // Smaller than its pane it is in the middle.
    program.app_mut().set_zoom(storvald::zoom_parts::UI_PREVIEW, 0.5);
    rest(&mut program);
    let fit: turbodot::PageFit = seen(&mut program, at).1.expect("drawn smaller");
    let corner: PointEpx = fit.to_window(PointEpx { x: fit.origin.x, y: fit.origin.y });
    assert!((corner.x - (pane.x + pane.w * 0.25)).0.abs() < 1.0 && (corner.y - (pane.y + pane.h * 0.25)).0.abs() < 1.0, "{corner:?} in {pane:?}");
}

/// Ctrl over the page turns Pick on, and the wheel with it zooms: its marks go
/// then, until Ctrl is pressed anew.
#[test]
fn a_zoom_ends_the_pick_that_ctrl_began() {
    let folder: PathBuf = project("preview_zoom_pick");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let path: &str = "ui/menu.gogo";
    std::fs::write(folder.join(path), "View menu {\n    Panel plate width=fill, height=fill, background=#203040\n    Label hello text=\"Hello\"\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, path);
    assert_eq!(previewed(&mut program, path, "hello"), (None, Some("Hello".to_string())));
    let at: PointEpx = in_preview(&mut program, path, |_, host| rect(host.ui, PREVIEW.pane).center()).expect("the file has a preview");
    let is_picking = |program: &mut Program<AppState>| in_preview(program, path, |_, host| host.ui.is_checked(PREVIEW.pick)).expect("the file has a preview");
    let hold = |program: &mut Program<AppState>, mods: Mods| {
        program.set_mods(mods);
        for step in 0..20 {
            program.mouse_moved(at + PointEpx { x: Epx((step % 2) as f32), y: Epx::ZERO }, 4.0, mods);
            frame(program, 1.0 / 60.0);
        }
    };
    hold(&mut program, Mods::CTRL);
    assert!(is_picking(&mut program));
    program.wheel(at, 1.0, Mods::CTRL);
    hold(&mut program, Mods::CTRL);
    assert!(!is_picking(&mut program) && marked(&mut program, path).iter().all(|(_, is_lines)| *is_lines), "the wheel turned");
    hold(&mut program, Mods::NONE);
    hold(&mut program, Mods::CTRL);
    assert!(is_picking(&mut program), "Ctrl anew");
}

/// The wheel scrolls a file's page with Pick on too, and the outline goes to
/// the box that is under the mouse then;
/// a click there is a first one. No control of the page is stepped. The page's
/// empty `Layers` stops no turn.
///
/// Red when the cover that takes the mouse keeps the wheel, or when the
/// outline stays on the box that scrolled away.
#[test]
fn the_wheel_scrolls_the_page_while_pick_is_on() {
    let folder: PathBuf = project("pick_wheel");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let path: &str = "ui/long.gogo";
    let source: &str = "View long {\n    Scroll all allow=vertical {\n        Column {\n            Panel first width=200, height=48, background=#203040\n            Panel second width=200, height=48, background=#304050\n            Slider third width=200, height=48, min=0, max=10, value=5\n            Panel rest width=200, height=3000, background=#405060\n        }\n    }\n    Layers overlay {\n    }\n}\n";
    std::fs::write(folder.join(path), source).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, path);
    read_file_to_the_end(&mut program, path);
    while in_preview(&mut program, path, |preview, _| preview.is_compiling()).expect("the file has a preview") {
        std::thread::sleep(Duration::from_millis(1));
        frame(&mut program, 1.0 / 60.0);
    }
    frame(&mut program, 1.0 / 60.0);
    let scroll = |program: &mut Program<AppState>| -> Epx {
        let mut y: Epx = Epx::ZERO;
        in_preview(program, path, |_, host| host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| y = host.ui.scroll_of(host.ui.page.find("all").expect("the list")).y));
        y
    };
    let turn = |program: &mut Program<AppState>, at: PointEpx, notches: f32, mods: Mods| {
        program.wheel(at, notches, mods);
        for _ in 0..3 {
            frame(program, 1.0 / 60.0);
        }
    };
    let notch: Epx = Epx(48.0);
    let first: PointEpx = shown_at(&mut program, path, "first");
    turn(&mut program, first, -1.0, Mods::NONE);
    assert_eq!(scroll(&mut program), notch, "Pick off");
    turn(&mut program, first, 1.0, Mods::NONE);
    let pick: PointEpx = in_preview(&mut program, path, |_, host| rect(host.ui, PREVIEW.pick).center()).expect("the file has a preview");
    tap_at(&mut program, pick, 2.0);
    program.mouse_moved(first, 3.0, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    let under = |program: &mut Program<AppState>| -> Vec<String> { marked(program, path).into_iter().filter(|(_, is_lines)| !is_lines).map(|(name, _)| name).collect() };
    assert_eq!(under(&mut program), ["first"]);
    turn(&mut program, first, -1.0, Mods::NONE);
    assert_eq!((scroll(&mut program), under(&mut program)), (notch, vec!["second".to_string()]), "Pick on");
    turn(&mut program, first, -1.0, Mods::NONE);
    assert_eq!((scroll(&mut program), under(&mut program)), (notch * 2.0, vec!["third".to_string()]));
    turn(&mut program, first, 1.0, Mods::NONE);
    assert_eq!((scroll(&mut program), under(&mut program)), (notch, vec!["second".to_string()]), "the Slider is not stepped");
    // Picked, scrolled, picked again at the same place: the box there now,
    // and no box under it when it is the same tall one.
    for (t, line) in [(4.0, 5), (5.0, 6), (6.0, 7), (7.0, 7)] {
        tap_at(&mut program, first, t);
        assert_eq!(caret_line(&mut program, path), Some(line));
        turn(&mut program, first, -1.0, Mods::NONE);
    }
}

/// Two groups of tabs, a file's text in the first: the wheel scrolls the text
/// up to its edge, where the bar between the groups takes a press.
///
/// Red when the outer part of a scroll bar there does not take the wheel.
#[test]
fn the_wheel_over_a_scroll_bar_beside_a_splitter_scrolls() {
    let folder: PathBuf = project("wheel_at_the_edge");
    std::fs::write(folder.join("long.txt"), "A line\n".repeat(400)).expect("written");
    let groups: &str = r#","layout":{"panes":{"row":[{"width":300,"tabs":["sidePane"]},{"fill":1,"name":"editors","tabs":["file:long.txt"]},{"fill":1,"tabs":["file:docs/plan.md"]}]}}"#;
    let mut program: Program<AppState> = started_with(&folder, r#"["long.txt","docs/plan.md"]"#, groups);
    frame(&mut program, 0.0);
    read_to_the_end(&mut program);
    read_file_to_the_end(&mut program, "long.txt");
    rest(&mut program);
    let code: RectEpx = in_file(&mut program, "long.txt", |_, host| rect(host.ui, FILE.code));
    let mut before: Epx = Epx::ZERO;
    for from_edge in [100.0, 8.0, 3.0, 0.5] {
        program.wheel(PointEpx { x: code.right() - Epx(from_edge), y: code.center().y }, -1.0, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
        let now: Epx = in_file(&mut program, "long.txt", |_, host| host.ui.scroll_of(FILE.code)).y;
        assert!(now > before, "{from_edge} from the edge: {now:?}");
        before = now;
    }
}

/// The mark of a line's box is drawn on the screen: an orange line at the
/// box's edge and a tint inside it. A box longer than the list it is in has
/// none past the list's end.
///
/// Red when the mark is kept and not drawn, its tint hides the page, or it
/// lies over what is beside the list.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_lines_box_is_marked_on_the_screen() {
    let folder: PathBuf = project("outline_drawn");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text: &str = "View menu background=#000000 {\n    Label hello text=\"Hello\", width=200, height=80, halign=center, valign=center\n    Scroll list width=100, height=60, halign=left, valign=top {\n        Rectangle long color=#0000FF, width=100, height=400\n    }\n}\n";
    std::fs::write(folder.join("ui/menu.gogo"), text).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    in_file(&mut program, "ui/menu.gogo", |file, host| file.show_at(host, 2));
    frame(&mut program, 1.0 / 60.0);
    let hello: RectEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| {
        let mut at: Option<RectEpx> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| at = Some(rect(host.ui, host.ui.page.find("hello").expect("the page has its Label"))));
        at.expect("a page shows")
    })
    .expect("the file has a preview");
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    let px: f32 = program.px_per_epx().0;
    let at = |x: Epx, y: Epx| picture.at((x.0 * px) as u32, (y.0 * px) as u32);
    let [red, green, blue, _] = at(hello.x + Epx(1.0), hello.y + hello.h / 2.0);
    assert!(red > 220 && green > 100 && green < 160 && blue < 60, "orange at the box's left edge: ({red}, {green}, {blue})");
    let [red, green, blue, _] = at(hello.x + hello.w - Epx(8.0), hello.y + hello.h - Epx(8.0));
    assert!(red > 25 && red < 60 && green < 40 && blue < 20, "the page's black with a tint inside it: ({red}, {green}, {blue})");
    in_file(&mut program, "ui/menu.gogo", |file, host| file.show_at(host, 4));
    frame(&mut program, 1.0 / 60.0);
    let list: RectEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| {
        let mut at: Option<RectEpx> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| at = Some(rect(host.ui, host.ui.page.find("list").expect("the page has its list"))));
        at.expect("a page shows")
    })
    .expect("the file has a preview");
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    let at = |x: Epx, y: Epx| picture.at((x.0 * px) as u32, (y.0 * px) as u32);
    let [red, _, blue, _] = at(list.x + Epx(50.0), list.y + Epx(40.0));
    assert!(red > 25 && blue > 180, "tinted in the list: {red} red, {blue} blue");
    assert_eq!(at(list.x + Epx(50.0), list.bottom() + Epx(20.0)), [0, 0, 0, 255], "the page itself under the list");
}

/// Draws the marks over a page, for a person to look at them
/// (`target/pictures/marks_*.png`): the caret's line and the box under the
/// mouse, what takes the mouse, and a page where nothing does.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn marks_are_drawn() {
    const FILE_AT: &str = "ui/menu.gogo";
    let mut program: Program<AppState> = pointed_at("marks_drawn");
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let save = |program: &mut Program<AppState>, name: &str| {
        frame(program, 1.0 / 60.0);
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("marks_{name}.png"));
        gpu.draw_program(program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    };
    in_file(&mut program, FILE_AT, |file, host| file.show_at(host, 17));
    let (pick, input): (PointEpx, PointEpx) = (tool_at(&mut program, FILE_AT, PREVIEW.pick), tool_at(&mut program, FILE_AT, PREVIEW.input));
    tap_at(&mut program, pick, 2.0);
    let heading: PointEpx = shown_at(&mut program, FILE_AT, "heading");
    program.mouse_moved(heading, 2.5, Mods::NONE);
    save(&mut program, "pick");
    tap_at(&mut program, pick, 3.0);
    tap_at(&mut program, input, 4.0);
    save(&mut program, "input");
    let mut folder: PathBuf = PathBuf::new();
    program.with_child_page::<ProjectPage>(shown_box(&program), |project, _| folder = project.folder().to_path_buf());
    std::fs::write(folder.join(FILE_AT), "View menu background=#2A2A30 {\n    Label word text=\"Plain\", font_color=white\n}\n").expect("written");
    assert!(program.files_changed(&[folder.join(FILE_AT)]));
    assert_eq!(previewed(&mut program, FILE_AT, "word"), (None, Some("Plain".to_string())));
    save(&mut program, "no_input");
}

/// Reveal says whether the boxes of the caret's line are marked on the page;
/// Pick marks the box under the mouse either way.
///
/// Red when Reveal turned off leaves a mark, takes Pick's too, or turned on
/// again shows none until the caret moves.
#[test]
fn reveal_turns_the_marks_of_the_line_off() {
    let mut program: Program<AppState> = pointed_at("reveal");
    const FILE_AT: &str = "ui/menu.gogo";
    let (reveal, pick): (PointEpx, PointEpx) = (tool_at(&mut program, FILE_AT, PREVIEW.reveal), tool_at(&mut program, FILE_AT, PREVIEW.pick));
    in_file(&mut program, FILE_AT, |file, host| file.show_at(host, 15));
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked(&mut program, FILE_AT), [("heading".to_string(), true)], "on at first");
    tap_at(&mut program, reveal, 2.0);
    frame(&mut program, 1.0 / 60.0);
    assert!(marked(&mut program, FILE_AT).is_empty());
    in_file(&mut program, FILE_AT, |file, host| file.show_at(host, 16));
    frame(&mut program, 1.0 / 60.0);
    assert!(marked(&mut program, FILE_AT).is_empty(), "the caret moved");
    tap_at(&mut program, pick, 3.0);
    let heading: PointEpx = shown_at(&mut program, FILE_AT, "heading");
    program.mouse_moved(heading, 3.5, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked(&mut program, FILE_AT), [("heading".to_string(), false)], "Pick's own");
    tap_at(&mut program, reveal, 4.0);
    program.unhover();
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked(&mut program, FILE_AT), [("sculpt".to_string(), true)], "the caret's line, at once");
}

/// Input marks every box that takes the mouse: a Button, a Panel with
/// `interactive=true`, and a list with no tint over what it holds. It follows
/// the page: a press that shows a box, and a save. A page with none says so.
///
/// Red when a box that takes no press is marked, a menu that a press opened is
/// not, the marks stay once Input is off, or a page where nothing takes the
/// mouse looks as if Input did nothing.
#[test]
fn input_marks_the_boxes_that_take_the_mouse() {
    const FILE_AT: &str = "ui/menu.gogo";
    const PAGE: &str = "View menu {\n    Column {\n        Panel plate background=#203040, width=80, height=40\n        Panel touched interactive=true, width=80, height=40\n        Button more text=\"More\", width=80, height=40, toggle=true {\n            when selected opened.visibility=visible\n        }\n        Button opened text=\"Opened\", width=80, height=40, visibility=gone\n        Scroll list width=80, height=40 {\n            Label word text=\"Word\"\n        }\n    }\n}\n";
    let folder: PathBuf = project("input_marks");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join(FILE_AT), PAGE).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, FILE_AT);
    assert_eq!(previewed(&mut program, FILE_AT, "word"), (None, Some("Word".to_string())));
    let named = |names: &[(&str, bool)]| -> Vec<(String, bool)> { names.iter().map(|(name, is_tinted)| (name.to_string(), *is_tinted)).collect() };
    assert_eq!(marked_for_input(&mut program, FILE_AT), (Vec::new(), false), "off at first");
    let input: PointEpx = tool_at(&mut program, FILE_AT, PREVIEW.input);
    tap_at(&mut program, input, 2.0);
    frame(&mut program, 1.0 / 60.0);
    let at_first = (named(&[("touched", true), ("more", true), ("list", false)]), false);
    assert_eq!(marked_for_input(&mut program, FILE_AT), at_first);
    let more: PointEpx = shown_at(&mut program, FILE_AT, "more");
    tap_at(&mut program, more, 3.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked_for_input(&mut program, FILE_AT), (named(&[("touched", true), ("more", true), ("opened", true), ("list", false)]), false), "a press opened it");
    for step in 0..120 {
        if !frame(&mut program, 1.0 / 60.0) {
            break;
        }
        assert!(step < 119, "Input on asks for frames without end");
    }
    // Saved with boxes that take no mouse.
    std::fs::write(folder.join(FILE_AT), "View menu {\n    Label word text=\"Plain\"\n}\n").expect("written");
    assert!(program.files_changed(&[folder.join(FILE_AT)]));
    assert_eq!(previewed(&mut program, FILE_AT, "word"), (None, Some("Plain".to_string())));
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked_for_input(&mut program, FILE_AT), (Vec::new(), true), "none, and it says so");
    tap_at(&mut program, input, 4.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(marked_for_input(&mut program, FILE_AT), (Vec::new(), false), "off");
}

/// What the page beside the open `.gogo` file at `path` shows of its
/// arrangement and its theme variant: whether `wide` (shown in `open`)
/// shows, and whether `hello` is tall (`height=$size`, 40 in `dark`).
fn posed(program: &mut Program<AppState>, path: &str) -> (bool, bool) {
    in_preview(program, path, |_, host| {
        let mut posed: Option<(bool, bool)> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let at = |name: &str| host.ui.page.find(name).unwrap_or_else(|| panic!("the page has `{name}`"));
            posed = Some((rect(host.ui, at("wide")).h > Epx::ZERO, rect(host.ui, at("hello")).h > Epx(30.0)));
        });
        posed.expect("a page shows")
    })
    .expect("the file has a preview")
}

/// The preview's toolbar has a drop-down of a `.gogo` file's arrangements and
/// one of its theme variants, its base and its defaults first, and a pick
/// moves the page. A save keeps the picks in the new page from its first
/// frame, while the file has them; a file with none shows neither.
///
/// Red when a list is missing or shows for a file with none, a pick moves
/// nothing, or a save takes the page back to its base or its defaults.
#[test]
fn a_preview_tries_its_arrangements_and_theme_variants() {
    let folder: PathBuf = project("arrangements");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text = |words: &str| format!("$size = 10\ntheme dark {{ $size = 40 }}\narrangement open\nwhen open {{\n    wide.visibility = visible\n}}\nView menu {{\n    Column width=fill {{\n        Label hello text=\"{words}\", height=$size\n        Label wide text=\"Wide\", visibility=gone\n    }}\n}}\n");
    std::fs::write(folder.join("ui/menu.gogo"), text("Hello")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    assert_eq!(posed(&mut program, "ui/menu.gogo"), (false, false), "its base and its defaults");
    // The rows of each drop-down that shows, and whether each is picked.
    let lists = |program: &mut Program<AppState>| -> Vec<(Vec<NodeId>, Vec<bool>)> {
        in_preview(program, "ui/menu.gogo", |_, host| {
            let shown = [(PREVIEW.arrangement, PREVIEW.arrangements.node()), (PREVIEW.variant, PREVIEW.variants.node())].into_iter().filter(|(list, _)| rect(host.ui, *list).w > Epx::ZERO);
            shown.map(|(_, repeat)| host.ui.rows(repeat)).map(|rows| (rows.clone(), rows.into_iter().map(|row| host.ui.is_checked(row)).collect())).collect()
        })
        .expect("the file has a preview")
    };
    let shown: Vec<(Vec<NodeId>, Vec<bool>)> = lists(&mut program);
    assert_eq!(shown.iter().map(|(_, picked)| picked.clone()).collect::<Vec<Vec<bool>>>(), [[true, false], [true, false]], "base and open, default and dark: the base and the defaults picked");
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.arrangement, shown[0].0[1], 2.0);
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.variant, shown[1].0[1], 3.0);
    assert_eq!(posed(&mut program, "ui/menu.gogo"), (true, true), "open, and dark");
    assert_eq!(lists(&mut program).iter().map(|(_, picked)| picked.clone()).collect::<Vec<Vec<bool>>>(), [[false, true], [false, true]]);
    std::fs::write(folder.join("ui/menu.gogo"), text("Saved")).expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Saved".to_string())));
    assert_eq!(posed(&mut program, "ui/menu.gogo"), (true, true), "the new page keeps both picks");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Plain\"\n    Label wide text=\"Wide\"\n}\n").expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Plain".to_string())));
    assert!(lists(&mut program).is_empty(), "no arrangement and no variant: no drop-down");
}

/// The state of the page beside the open `.gogo` file at `path`: whether
/// its Button `pin` is on, and whether something of it moves (its
/// entrance).
fn page_state(program: &mut Program<AppState>, path: &str) -> (bool, bool) {
    in_preview(program, path, |_, host| {
        let mut state: Option<(bool, bool)> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let pin: NodeId = host.ui.page.find("pin").expect("the page has its Button");
            state = Some((host.ui.is_checked(pin), host.ui.runtime.is_moving()));
        });
        state.expect("a page shows")
    })
    .expect("the file has a preview")
}

/// A save keeps what was done in a `.gogo` file's page when the new page
/// has the same boxes: a Button turned on stays on. A save that adds a box
/// starts the page as new. The "Entrances" switch says whether the page's
/// `on:show` entrances play: on, they play when it shows and at each save;
/// off, every box is in place at once; turned on again, they play at once.
///
/// Red when a save turns the Button off, a page of other boxes keeps it
/// on, the entrances play with the switch off, or turning it on plays
/// nothing.
#[test]
fn a_save_keeps_what_was_done_in_the_page() {
    let folder: PathBuf = project("keep_state");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text = |words: &str, more: &str| format!("anim fadeIn {{ fade.opacity from=0, to=1, duration=5 }}\nView menu {{\n    Column width=fill {{\n        Label hello text=\"{words}\"\n        Button pin text=\"Pin\", toggle=true, width=200, height=60\n        Label fade text=\"Fade\", on:show=play(fadeIn)\n{more}    }}\n}}\n");
    let save = |program: &mut Program<AppState>, words: &str, more: &str| {
        std::fs::write(folder.join("ui/menu.gogo"), text(words, more)).expect("written");
        assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
        assert_eq!(previewed(program, "ui/menu.gogo", "hello"), (None, Some(words.to_string())));
    };
    std::fs::write(folder.join("ui/menu.gogo"), text("One", "")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("One".to_string())));
    assert_eq!(page_state(&mut program, "ui/menu.gogo"), (false, true), "its entrance plays");
    let pin: PointEpx = shown_at(&mut program, "ui/menu.gogo", "pin");
    tap_at(&mut program, pin, 2.0);
    assert!(page_state(&mut program, "ui/menu.gogo").0, "turned on");
    save(&mut program, "Two", "");
    assert_eq!(page_state(&mut program, "ui/menu.gogo"), (true, true), "the same boxes: still on, and the entrance plays again");
    save(&mut program, "Three", "        Label more text=\"More\"\n");
    assert!(!page_state(&mut program, "ui/menu.gogo").0, "another box: a new page");
    let entrances: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.entrances).center()).expect("the file has a preview");
    tap_at(&mut program, entrances, 3.0);
    save(&mut program, "Four", "");
    assert!(!page_state(&mut program, "ui/menu.gogo").1, "the switch off: in place at once");
    tap_at(&mut program, entrances, 4.0);
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Four".to_string())));
    assert!(page_state(&mut program, "ui/menu.gogo").1, "turned on: they play at once");
}

/// A page whose View names a `page_transition` comes in by it at each save
/// while "Entrances" is on. Off, the page is in place at once.
///
/// Red when a page turns in at each letter typed though "Entrances" is off.
#[test]
fn a_page_comes_in_by_its_transition_only_with_entrances_on() {
    let folder: PathBuf = project("transition_off");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text = |words: &str| format!("View menu page_transition=turnstile {{\n    Column width=fill {{\n        Label hello text=\"{words}\"\n        Button pin text=\"Pin\", toggle=true, width=200, height=60\n    }}\n}}\n");
    let save = |program: &mut Program<AppState>, words: &str| {
        std::fs::write(folder.join("ui/menu.gogo"), text(words)).expect("written");
        assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
        assert_eq!(previewed(program, "ui/menu.gogo", "hello"), (None, Some(words.to_string())));
    };
    std::fs::write(folder.join("ui/menu.gogo"), text("One")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("One".to_string())));
    save(&mut program, "Two");
    assert!(page_state(&mut program, "ui/menu.gogo").1, "the page turns in");
    let entrances: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.entrances).center()).expect("the file has a preview");
    tap_at(&mut program, entrances, 3.0);
    save(&mut program, "Three");
    assert!(!page_state(&mut program, "ui/menu.gogo").1, "the switch off: in place at once");
}

/// A box picked with Pick stays picked, and the toolbar shows it in a
/// state with no mouse on it: held stays held while the mouse moves over
/// the page and through a save that keeps the page's boxes; "at rest" lets
/// it go; a save of other boxes ends the pick.
///
/// Red when a forced state is lost to the mouse or to a save, or the
/// drop-down of states stays for a page whose boxes changed.
#[test]
fn a_picked_box_is_shown_in_a_state() {
    let folder: PathBuf = project("force_state");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text = |more: &str| format!("View menu {{\n    Column width=fill {{\n        Label hello text=\"Hello\"\n        Button pin text=\"Pin\", width=200, height=60\n{more}    }}\n}}\n");
    std::fs::write(folder.join("ui/menu.gogo"), text("")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    let tool = |program: &mut Program<AppState>, tool: NodeId| in_preview(program, "ui/menu.gogo", |_, host| rect(host.ui, tool).center()).expect("the file has a preview");
    let is_held = |program: &mut Program<AppState>| -> bool {
        in_preview(program, "ui/menu.gogo", |_, host| {
            let mut held: bool = false;
            // "held" holds the Button hovered too, as a press under the
            // mouse is.
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let pin: NodeId = host.ui.page.find("pin").expect("the page has its Button");
                held = host.ui.runtime.has(pin, turbodot::gogo::runtime::HELD) && host.ui.runtime.has(pin, turbodot::gogo::runtime::HOVERED);
            });
            held
        })
        .expect("the file has a preview")
    };
    let has_states = |program: &mut Program<AppState>| in_preview(program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.shown_as).w > Epx::ZERO).expect("the file has a preview");
    assert!(!has_states(&mut program), "no box picked: no states");
    let pick: PointEpx = tool(&mut program, PREVIEW.pick);
    tap_at(&mut program, pick, 2.0);
    let pin: PointEpx = shown_at(&mut program, "ui/menu.gogo", "pin");
    program.mouse_button(Buttons::PRIMARY, true, pin, 3.0, Mods::NONE);
    program.mouse_button(Buttons::PRIMARY, false, pin, 3.05, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert!(has_states(&mut program), "a box picked: its states");
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.shown_as, PREVIEW.as_held, 4.0);
    assert!(is_held(&mut program), "held with no finger on it");
    let hello: PointEpx = shown_at(&mut program, "ui/menu.gogo", "hello");
    program.mouse_moved(pin, 4.5, Mods::NONE);
    program.mouse_moved(hello, 4.6, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    assert!(is_held(&mut program), "the mouse came and went");
    std::fs::write(folder.join("ui/menu.gogo"), text("").replace("Hello", "Saved")).expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Saved".to_string())));
    assert!(is_held(&mut program) && has_states(&mut program), "a save of the same boxes keeps it");
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.shown_as, PREVIEW.as_rest, 5.0);
    assert!(!is_held(&mut program), "at rest");
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.shown_as, PREVIEW.as_held, 6.0);
    std::fs::write(folder.join("ui/menu.gogo"), text("        Label more text=\"More\"\n")).expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    assert!(!has_states(&mut program) && !is_held(&mut program), "other boxes: no box picked");
}

/// The readout of the box picked in the page beside the open `.gogo`
/// file at `path`, as Markdown; `None` while it does not show.
fn why_shown(program: &mut Program<AppState>, path: &str) -> Option<String> {
    in_preview(program, path, |_, host| (rect(host.ui, PREVIEW.why_panel).h > Epx::ZERO).then(|| host.ui.source_of(PREVIEW.why).unwrap_or_default().to_string())).expect("the file has a preview")
}

/// A box picked with Pick says why it is as big as it is, the room its
/// parent gives it, and where each of its words is written, with a link
/// to each line: a cut path that gives way in its Row; a Button whose
/// style and `when` are in another file, the `when` "now" once the
/// toolbar holds the Button hovered. A save of the same boxes tells the
/// new sizes. The readout sits under the page and hides none of it: a box
/// at the page's bottom is picked too.
///
/// Red when the readout does not show for a box picked, tells another
/// rule than the layout's, names a line or a file wrongly, stays behind a
/// forced state or a save, or hides a part of the page.
#[test]
fn a_picked_box_says_why_it_is_this_size() {
    let folder: PathBuf = project("why_size");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/look.gogo"), "style Tool padding=4 {\n    when hovered background=#FF0000\n}\n").expect("written");
    let text = |width: u32| format!("uses \"look.gogo\"\nView menu {{\n    Row bar width={width}, height=40, spacing=4 {{\n        Label path text=\"crates/app/ui/effect_select.gogo\", clip_text=path\n        Button copy .Tool, text=\"Copy\"\n    }}\n    Label low text=\"Low\", valign=bottom\n}}\n");
    std::fs::write(folder.join("ui/menu.gogo"), text(200)).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "copy"), (None, Some("Copy".to_string())));
    assert_eq!(why_shown(&mut program, "ui/menu.gogo"), None, "no box picked");
    let tool = |program: &mut Program<AppState>, tool: NodeId| in_preview(program, "ui/menu.gogo", |_, host| rect(host.ui, tool).center()).expect("the file has a preview");
    let pick: PointEpx = tool(&mut program, PREVIEW.pick);
    tap_at(&mut program, pick, 2.0);
    let click = |program: &mut Program<AppState>, at: PointEpx, t: f64| {
        program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, at, t + 0.05, Mods::NONE);
        frame(program, 1.0 / 60.0);
    };
    let path: PointEpx = shown_at(&mut program, "ui/menu.gogo", "path");
    click(&mut program, path, 3.0);
    let why: String = why_shown(&mut program, "ui/menu.gogo").expect("a box picked: its readout");
    assert!(why.starts_with("**Label path** · [menu.gogo:4](line:4)"), "{why}");
    assert!(why.contains("Width ") && why.contains("its Row is short, and a cut label (`clip_text=` · [menu.gogo:4](line:4)) gives way first."), "{why}");
    assert!(why.contains("**Its Row** · [menu.gogo:3](line:3) — 200 × ") && why.contains("; 2 boxes side by side, 4 apart; this one is box 1 of 2."), "{why}");
    assert!(why.contains("- `clip_text=` · [menu.gogo:4](line:4)"), "{why}");
    let is_under: bool = in_preview(&mut program, "ui/menu.gogo", |_, host| {
        let pane: RectEpx = rect(host.ui, PREVIEW.pane);
        rect(host.ui, PREVIEW.why_panel).y >= pane.y + pane.h
    })
    .expect("the file has a preview");
    assert!(is_under, "the readout under the page");
    let copy: PointEpx = shown_at(&mut program, "ui/menu.gogo", "copy");
    click(&mut program, copy, 4.0);
    let why: String = why_shown(&mut program, "ui/menu.gogo").expect("a box picked: its readout");
    assert!(why.starts_with("**Button copy** · [menu.gogo:5](line:5)"), "{why}");
    assert!(why.contains("- `padding=` · [look.gogo:1](line:1:ui/look.gogo)"), "{why}");
    assert!(why.contains("- `when hovered` · [look.gogo:2](line:2:ui/look.gogo): `background=`, not now"), "{why}");
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.shown_as, PREVIEW.as_hovered, 5.0);
    let why: String = why_shown(&mut program, "ui/menu.gogo").expect("a box picked: its readout");
    assert!(why.contains("`background=`, now"), "held hovered by the toolbar, in the frame it was asked: {why}");
    std::fs::write(folder.join("ui/menu.gogo"), text(260)).expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "copy"), (None, Some("Copy".to_string())));
    let why: String = why_shown(&mut program, "ui/menu.gogo").expect("the same boxes: still picked");
    assert!(why.contains("**Its Row** · [menu.gogo:3](line:3) — 260 × 40 "), "the saved width, in the frame it shows: {why}");
    let low: PointEpx = shown_at(&mut program, "ui/menu.gogo", "low");
    click(&mut program, low, 6.0);
    let why: String = why_shown(&mut program, "ui/menu.gogo").expect("a box picked: its readout");
    assert!(why.starts_with("**Label low** · [menu.gogo:7](line:7)"), "a box at the page's bottom: {why}");
}

/// A click again with Pick at the same place picks the box under the one
/// picked: a label, the plate under it, the box that holds both, the
/// page, and the label again. A click at another place, or the first one
/// after Pick is turned on again, picks the top box there. The readout's size lines are one block, a line each; its bar
/// drags its height, and the height is kept for the next file's readout.
///
/// Red when a click again picks the same box, the boxes under the mouse
/// are not all picked in turn, the size lines stand apart, or a dragged
/// height is lost.
#[test]
fn a_click_again_picks_the_box_under_and_the_readout_has_a_bar() {
    let folder: PathBuf = project("pick_under");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text: &str = "View menu {\n    Layers stack width=200, height=100, halign=left, valign=top {\n        Panel back width=fill, height=fill, background=#203040\n        Label word text=\"Word\", halign=center, valign=center\n    }\n}\n";
    std::fs::write(folder.join("ui/menu.gogo"), text).expect("written");
    std::fs::write(folder.join("ui/other.gogo"), "View other {\n    Label hi text=\"Hi\"\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "word"), (None, Some("Word".to_string())));
    let pick: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.pick).center()).expect("the file has a preview");
    tap_at(&mut program, pick, 2.0);
    let click = |program: &mut Program<AppState>, at: PointEpx, t: f64| {
        program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, at, t + 0.05, Mods::NONE);
        frame(program, 1.0 / 60.0);
    };
    let title = |program: &mut Program<AppState>| why_shown(program, "ui/menu.gogo").expect("a box picked: its readout").lines().next().unwrap_or_default().to_string();
    let word: PointEpx = shown_at(&mut program, "ui/menu.gogo", "word");
    for (step, picked) in ["**Label word**", "**Panel back**", "**Layers stack**", "**View menu**", "**Label word**"].into_iter().enumerate() {
        // A hand moves a little between its clicks.
        click(&mut program, PointEpx { x: word.x + Epx(step as f32), y: word.y }, 3.0 + step as f64);
        assert!(title(&mut program).starts_with(picked), "click {step}: {}", title(&mut program));
    }
    let back: PointEpx = PointEpx { x: word.x - Epx(80.0), y: word.y };
    click(&mut program, back, 9.0);
    assert!(title(&mut program).starts_with("**Panel back**"), "the top box at another place: {}", title(&mut program));
    // Pick off and on: the next click starts at the top again.
    tap_at(&mut program, pick, 9.5);
    tap_at(&mut program, pick, 9.6);
    click(&mut program, back, 9.7);
    assert!(title(&mut program).starts_with("**Panel back**"), "Pick turned on again: {}", title(&mut program));
    let why: String = why_shown(&mut program, "ui/menu.gogo").expect("a box picked: its readout");
    let size_block: &str = why.split("\n\n").next().unwrap_or_default();
    assert!(size_block.contains("  \n**Width ") && size_block.contains("  \n**Height ") && size_block.contains("  \n**Its Layers**"), "one block, a line each: {why:?}");

    let (bar, panel): (RectEpx, RectEpx) = in_preview(&mut program, "ui/menu.gogo", |_, host| (rect(host.ui, PREVIEW.why_split), rect(host.ui, PREVIEW.why_panel))).expect("the file has a preview");
    assert!(bar.h > Epx::ZERO && bar.bottom() <= panel.y + Epx(0.5), "the bar over the readout: {bar:?} {panel:?}");
    let grab: PointEpx = PointEpx { x: bar.x + bar.w / 2.0, y: bar.y + bar.h / 2.0 };
    program.mouse_moved(grab, 10.0, Mods::NONE);
    program.mouse_button(Buttons::PRIMARY, true, grab, 10.1, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    program.mouse_moved(PointEpx { x: grab.x, y: grab.y - Epx(60.0) }, 10.2, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    program.mouse_button(Buttons::PRIMARY, false, PointEpx { x: grab.x, y: grab.y - Epx(60.0) }, 10.3, Mods::NONE);
    frame(&mut program, 1.0 / 60.0);
    let taller: Epx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.why_panel).h).expect("the file has a preview");
    assert!((taller - panel.h - Epx(60.0)).0.abs() < 1.0, "dragged 60 up: {} to {}", panel.h.0, taller.0);
    assert_eq!(program.app().settings.why_panel_height, Some(taller.0.round() as u32), "kept");

    open(&mut program, "ui/other.gogo");
    assert_eq!(previewed(&mut program, "ui/other.gogo", "hi"), (None, Some("Hi".to_string())));
    let pick: PointEpx = in_preview(&mut program, "ui/other.gogo", |_, host| rect(host.ui, PREVIEW.pick).center()).expect("the file has a preview");
    tap_at(&mut program, pick, 11.0);
    let hi: PointEpx = shown_at(&mut program, "ui/other.gogo", "hi");
    click(&mut program, hi, 12.0);
    let other: Epx = in_preview(&mut program, "ui/other.gogo", |_, host| rect(host.ui, PREVIEW.why_panel).h).expect("the file has a preview");
    assert!((other - taller).0.abs() < 1.0, "the other file's readout as tall, in the frame it shows: {} and {}", other.0, taller.0);
}

/// In a narrow window the preview's tools that do not fit its toolbar
/// wait in a list its "…" button opens; in a wide one every tool is in
/// the toolbar and there is no button.
///
/// Red when a tool runs past the toolbar's edge in a narrow window, or
/// the button shows while every tool fits.
#[test]
fn the_previews_tools_that_do_not_fit_wait_behind_a_more_button() {
    let folder: PathBuf = project("narrow_tools");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Hello\"\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    // (the toolbar's right edge, the "…" button's width, the right edge of
    // its last tool in the row, `longerTexts`)
    let tools = |program: &mut Program<AppState>| {
        in_preview(program, "ui/menu.gogo", |_, host| {
            let more: NodeId = host.ui.page.find("tools#more").expect("the toolbar's button");
            (rect(host.ui, PREVIEW.tools).right(), rect(host.ui, more).w, rect(host.ui, PREVIEW.longer_texts).right())
        })
        .expect("the file has a preview")
    };
    let wide: SizeEpx = SizeEpx::new(2400.0, WINDOW_SIZE_EPX.h.0);
    program.frame(wide, 1.0 / 60.0);
    let (bar_right, more_w, last_right) = tools(&mut program);
    assert!(more_w == Epx::ZERO && last_right > Epx::ZERO && last_right <= bar_right, "wide: every tool in the toolbar, no button, in the frame of the new size ({bar_right:?}, {more_w:?}, {last_right:?})");
    let narrow: SizeEpx = SizeEpx::new(700.0, WINDOW_SIZE_EPX.h.0);
    program.frame(narrow, 1.0 / 60.0);
    let (bar_right, more_w, last_right) = tools(&mut program);
    assert!(more_w > Epx::ZERO, "narrow: the button shows ({bar_right:?})");
    assert!(last_right <= bar_right, "no tool past the toolbar's edge: {last_right:?} past {bar_right:?}");
}

/// The rows of the repeat `tasks` of the page beside the open `.gogo`
/// file at `path`, and whether its Button `pin` is on.
fn task_rows(program: &mut Program<AppState>, path: &str) -> (usize, bool) {
    in_preview(program, path, |_, host| {
        let mut rows: Option<(usize, bool)> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let tasks: NodeId = host.ui.page.find("tasks").expect("the page has its repeat");
            let pin: NodeId = host.ui.page.find("pin").expect("the page has its Button");
            rows = Some((host.ui.rows(tasks).len(), host.ui.is_checked(pin)));
        });
        rows.expect("a page shows")
    })
    .expect("the file has a preview")
}

/// A page with a `repeat` shows 3 made-up rows in it, and the toolbar
/// picks 0, 3 or 10; a save keeps the pick and what was done in the page.
/// A page with no repeat shows no such drop-down.
///
/// Red when a repeat shows no rows, a pick changes nothing, a save takes
/// the rows back to 3, or the drop-down shows for a page with no repeat.
#[test]
fn a_repeat_shows_made_up_rows_in_a_preview() {
    let folder: PathBuf = project("sample_rows");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text = |words: &str| format!("View menu {{\n    Column width=fill {{\n        Label hello text=\"{words}\"\n        Button pin text=\"Pin\", toggle=true, width=200, height=60\n        repeat tasks by $item.id {{\n            empty {{ Label text=\"Nothing yet\" }}\n            Label text=$item.title\n        }}\n    }}\n}}\n");
    std::fs::write(folder.join("ui/menu.gogo"), text("One")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("One".to_string())));
    assert_eq!(task_rows(&mut program, "ui/menu.gogo"), (3, false), "3 rows from the first frame");
    let is_shown = |program: &mut Program<AppState>| in_preview(program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.sample_rows).w > Epx::ZERO).expect("the file has a preview");
    assert!(is_shown(&mut program), "a repeat: how many rows it shows");
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.sample_rows, PREVIEW.ten_rows, 2.0);
    assert_eq!(task_rows(&mut program, "ui/menu.gogo"), (10, false));
    let pin: PointEpx = shown_at(&mut program, "ui/menu.gogo", "pin");
    tap_at(&mut program, pin, 3.0);
    std::fs::write(folder.join("ui/menu.gogo"), text("Saved")).expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Saved".to_string())));
    assert_eq!(task_rows(&mut program, "ui/menu.gogo"), (10, true), "a save keeps the pick and the Button");
    pick_tool(&mut program, "ui/menu.gogo", PREVIEW.sample_rows, PREVIEW.no_rows, 4.0);
    assert_eq!(task_rows(&mut program, "ui/menu.gogo").0, 0);
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Plain\"\n}\n").expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Plain".to_string())));
    assert!(!is_shown(&mut program), "no repeat: nothing to pick");
}

/// "Longer text" shows the page in a made-up language, every text about
/// 40% longer, and keeps what was done in it; a save keeps it on, and
/// turned off the texts are as written.
///
/// Red when the switch changes no text, makes a new page of the same
/// boxes, or a save takes the texts back.
#[test]
fn longer_text_shows_a_page_in_a_made_up_language() {
    let folder: PathBuf = project("longer_texts");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let text = |words: &str| format!("View menu {{\n    Column width=fill {{\n        Label hello text=\"{words}\"\n        Button pin text=\"Pin\", toggle=true, width=200, height=60\n    }}\n}}\n");
    std::fs::write(folder.join("ui/menu.gogo"), text("Hello")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/menu.gogo");
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Hello".to_string())));
    let pin: PointEpx = shown_at(&mut program, "ui/menu.gogo", "pin");
    tap_at(&mut program, pin, 2.0);
    let longer: PointEpx = in_preview(&mut program, "ui/menu.gogo", |_, host| rect(host.ui, PREVIEW.longer_texts).center()).expect("the file has a preview");
    tap_at(&mut program, longer, 3.0);
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Héllöhé".to_string())));
    assert!(page_state(&mut program, "ui/menu.gogo").0, "the same boxes: the Button stays on");
    std::fs::write(folder.join("ui/menu.gogo"), text("Saved")).expect("written");
    assert!(program.files_changed(&[folder.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Sávédsá".to_string())), "a save keeps it on");
    tap_at(&mut program, longer, 4.0);
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Saved".to_string())));
}

/// "Copy" right after the path over a file puts the file's path on the
/// clipboard: the path of the file whose pane shows, with two open. The
/// path is drawn to lose folders from its middle when it is cut.
///
/// Red when the button is not right after the path, the path is cut at
/// its end, the button asks nothing of the device, or copies another
/// file's path.
#[test]
fn copy_puts_a_files_path_on_the_clipboard() {
    let folder: PathBuf = project("copy_path");
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "docs", 2.0);
    double_tap_file(&mut program, "docs/plan.md", 3.0);
    double_tap_file(&mut program, "readme.md", 4.0);
    assert_eq!(shown_path(&program).as_deref(), Some("readme.md"));
    let copy: PointEpx = {
        let ui: &PageUi = content(&program);
        let pane: NodeId = ui.rows(PROJECT.open_files).into_iter().find(|pane| rect(ui, *pane).w > Epx::ZERO).expect("a pane shows");
        let (path, copy): (RectEpx, RectEpx) = (rect(ui, PROJECT.open_files.at(pane).file_path), rect(ui, PROJECT.open_files.at(pane).copy_path));
        // "readme.md" in letters 11 tall is some 60 wide.
        assert!(path.w > Epx::ZERO && path.w < Epx(120.0), "as wide as its words: {path:?}");
        assert_eq!(copy.x, path.x + path.w + Epx(4.0), "right after the path");
        assert!(ui.draws.iter().any(|draw| matches!(draw, Draw::Text { rect, clip: ClipText::Path, .. } if rect.x >= path.x && rect.right() <= path.right())), "the path is drawn to be cut as a path");
        copy.center()
    };
    while program.take_platform_ask().is_some() {}
    tap_at(&mut program, copy, 5.0);
    assert_eq!(program.take_platform_ask(), Some(PlatformAsk::CopyText { text: "readme.md".to_string() }));
}

/// "Copy" right after the path under the project's name puts the project's
/// whole path on the clipboard, also when the side pane is too narrow to
/// show all of it.
///
/// Red when the button is not right after the path, a long path pushes it
/// out of the pane, or it copies nothing or another path.
#[test]
fn copy_puts_the_projects_path_on_the_clipboard() {
    let folder: PathBuf = project("copy_project_path").join("a folder with a long name/and one more in it/the project");
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let mut program: Program<AppState> = opened(&folder);
    let copy: PointEpx = {
        let (ui, tree): (&PageUi, &PageUi) = (content(&program), tree_ui(&program));
        let (side, path, copy): (RectEpx, RectEpx, RectEpx) = (rect(ui, PROJECT.side_pane), rect(tree, TREE.project_path), rect(tree, TREE.copy_project_path));
        assert!(path.w > Epx::ZERO && copy.w > Epx::ZERO, "both show: {path:?}, {copy:?}");
        assert_eq!(copy.x, path.x + path.w + Epx(4.0), "right after the path");
        assert!(copy.right() <= side.right(), "in the pane: {copy:?} in {side:?}");
        assert!(tree.draws.iter().any(|draw| matches!(draw, Draw::Text { rect, clip: ClipText::Path, .. } if rect.x >= path.x && rect.right() <= path.right())), "the path is drawn to be cut as a path");
        copy.center()
    };
    while program.take_platform_ask().is_some() {}
    tap_at(&mut program, copy, 2.0);
    assert_eq!(program.take_platform_ask(), Some(PlatformAsk::CopyText { text: folder.display().to_string() }));
}

/// The file the picture `moon` of the page beside the open `.gogo` file at
/// `path` was read from, with the hash of what it holds.
fn read_from_in(program: &mut Program<AppState>, path: &str) -> String {
    let moon: Value = in_preview(program, path, |_, host| {
        let mut moon: Option<Value> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| moon = host.ui.page.prop(host.ui.page.find("moon").expect("an Image"), PropKey::Source));
        moon.expect("a page shows")
    })
    .expect("the file has a preview");
    let Value::VImage(moon) = moon else { panic!("{moon:?}") };
    program.assets().images.name(moon).to_string()
}

/// A page of a crate in a workspace finds its pictures in the
/// workspace's folder first, as FanRust's build reads them, then in its
/// crate's. With the crate's folder open alone, the workspace's is not
/// looked in, and the preview says to open it.
///
/// Red when `res://` is read from the crate's folder first, or from above
/// the open folder, or the preview says nothing of the workspace.
#[test]
fn a_pages_pictures_are_found_where_its_workspace_keeps_them() {
    let folder: PathBuf = project("res_workspace");
    std::fs::write(folder.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/app\"]\n").expect("written");
    let app: PathBuf = folder.join("crates/app");
    std::fs::create_dir_all(app.join("ui")).expect("the folder can be made");
    std::fs::write(app.join("Cargo.toml"), "[package]").expect("written");
    let picture = |red: u8| Picture { width: 3, height: 2, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: [red, 100, 50, 255].repeat(6).into_boxed_slice() } };
    std::fs::create_dir_all(folder.join("assets")).expect("the folder can be made");
    picture(200).save_png(&folder.join("assets/moon.png")).expect("the picture can be written");
    let text: &str = "View menu {\n    Label hello text=\"Moon\"\n    Image moon source=\"res://assets/moon.png\"\n}\n";
    std::fs::write(app.join("ui/menu.gogo"), text).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "crates/app/ui/menu.gogo");
    assert_eq!(previewed(&mut program, "crates/app/ui/menu.gogo", "hello"), (None, Some("Moon".to_string())), "found in the workspace's folder");
    let read_from = |program: &mut Program<AppState>| read_from_in(program, "crates/app/ui/menu.gogo");
    assert!(read_from(&mut program).starts_with(&folder.join("assets/moon.png").display().to_string()));
    std::fs::create_dir_all(app.join("assets")).expect("the folder can be made");
    picture(10).save_png(&app.join("assets/sun.png")).expect("the picture can be written");
    picture(20).save_png(&app.join("assets/moon.png")).expect("the picture can be written");
    std::fs::write(app.join("ui/menu.gogo"), text.replace("Moon", "Both").replace("}\n", "    Image sun source=\"res://assets/sun.png\"\n}\n")).expect("written");
    assert!(program.files_changed(&[app.join("ui/menu.gogo")]));
    assert_eq!(previewed(&mut program, "crates/app/ui/menu.gogo", "hello"), (None, Some("Both".to_string())), "the sun: the crate's");
    assert!(read_from(&mut program).starts_with(&folder.join("assets/moon.png").display().to_string()), "both have the moon: the workspace's first");
    // The crate's folder open alone: its workspace lies above it.
    let mut alone: Program<AppState> = opened(&app);
    open(&mut alone, "ui/menu.gogo");
    let (problem, words): (Option<String>, Option<String>) = previewed(&mut alone, "ui/menu.gogo", "hello");
    assert_eq!(words.as_deref(), Some("Both"));
    assert_eq!(problem, Some(format!("Open {}, its workspace, to find its pictures and fonts.", folder.display())));
    assert!(read_from_in(&mut alone, "ui/menu.gogo").starts_with(&app.join("assets/moon.png").display().to_string()), "the open folder's, never above it");
}

/// A `.gogo` file of widgets shows each widget it declares, one under
/// another with its name over it, and not those of a file it `uses`; a file
/// of `$values` alone says it has nothing to show.
///
/// Red when a file of widgets shows no page, or shows a widget of a file
/// it uses.
#[test]
fn a_file_of_widgets_shows_its_widgets() {
    let folder: PathBuf = project("widgets");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/look.gogo"), "$ink = #FF0000\n").expect("written");
    std::fs::write(folder.join("ui/badge.gogo"), "widget Badge {\n    Label words text=\"New\"\n}\n").expect("written");
    std::fs::write(folder.join("ui/parts.gogo"), "uses \"badge.gogo\"\nuses \"look.gogo\"\nwidget Pill {\n    Label words text=\"Pill\", font_color=$ink\n}\nwidget Chip {\n    Badge inner\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/parts.gogo");
    assert_eq!(previewed(&mut program, "ui/parts.gogo", "name0"), (None, Some("Chip".to_string())));
    assert_eq!(previewed(&mut program, "ui/parts.gogo", "name1"), (None, Some("Pill".to_string())));
    let names: usize = in_preview(&mut program, "ui/parts.gogo", |_, host| {
        let mut names: usize = 0;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| names = (0..4).filter(|at| host.ui.page.find(&format!("name{at}")).is_some()).count());
        names
    })
    .expect("the file has a preview");
    assert_eq!(names, 2, "its own two widgets, not Badge of the file it uses");
    open(&mut program, "ui/look.gogo");
    assert_eq!(previewed(&mut program, "ui/look.gogo", "name0"), (Some("No View or widget to show.".to_string()), None));
}

/// A widget made to be a List's row (its body a `ListItem`) shows as the
/// rows of a List, and one made to be a Tree's row (a `TreeItem`) as the
/// rows of a Tree: as many as the rows tool says, 3 at first.
///
/// Red when a row's widget shows a problem and no page, or its rows do not
/// follow the rows tool.
#[test]
fn a_rows_widget_shows_as_rows_of_a_list() {
    let folder: PathBuf = project("row_widgets");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/rows.gogo"), "widget FileRow {\n    ListItem height=24 {\n        Label words text=\"File\"\n    }\n}\nwidget FolderRow {\n    TreeItem height=24 {\n        Label words text=\"Folder\"\n    }\n}\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/rows.gogo");
    assert_eq!(previewed(&mut program, "ui/rows.gogo", "name0"), (None, Some("FileRow".to_string())), "no problem: a page");
    let rows = |program: &mut Program<AppState>| -> (usize, usize) {
        in_preview(program, "ui/rows.gogo", |_, host| {
            let mut rows: Option<(usize, usize)> = None;
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let count = |name: &str| host.ui.rows(host.ui.page.find(name).unwrap_or_else(|| panic!("the page has `{name}`"))).len();
                rows = Some((count("row0"), count("row1")));
            });
            rows.expect("a page shows")
        })
        .expect("the file has a preview")
    };
    assert_eq!(rows(&mut program), (3, 3), "3 rows at first, in the List and in the Tree");
    let tall: (Epx, Epx) = in_preview(&mut program, "ui/rows.gogo", |_, host| {
        let mut tall: Option<(Epx, Epx)> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let h = |name: &str| rect(host.ui, host.ui.page.find(name).unwrap_or_else(|| panic!("the page has `{name}`"))).h;
            tall = Some((h("rows0"), h("rows1")));
        });
        tall.expect("a page shows")
    })
    .expect("the file has a preview");
    assert!(tall.0 >= Epx(72.0) && tall.1 >= Epx(72.0), "the 3 rows show whole: {tall:?}");
    pick_tool(&mut program, "ui/rows.gogo", PREVIEW.sample_rows, PREVIEW.ten_rows, 2.0);
    assert_eq!(rows(&mut program), (10, 10), "\"10 rows\"");
    pick_tool(&mut program, "ui/rows.gogo", PREVIEW.sample_rows, PREVIEW.no_rows, 3.0);
    assert_eq!(rows(&mut program), (0, 0), "\"0 rows\"");
}

/// The look of a control (`widget Dot for=Radio`) shows as the body of
/// that control: in a Radio, picked and not, in a Check, on and off, in a
/// Button. A widget whose body is a Radio shows twice in a `choice`. A
/// widget that cannot show says which one, why, and the line it is on.
///
/// Red when a control's look or a Radio shows a problem and no page, a
/// Radio or a Check does not show both of its sides, or a widget that
/// cannot show is not named, or another is named in its place.
#[test]
fn a_controls_look_shows_in_its_control() {
    let folder: PathBuf = project("control_looks");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(
        folder.join("ui/looks.gogo"),
        "widget Dot for=Radio {\n    Panel plate width=20, height=20\n}\nwidget Tick for=Check {\n    Panel plate width=20, height=20\n}\nwidget Face for=Button {\n    Panel plate width=20, height=20\n}\nwidget Size {\n    Radio size text=\"Size\"\n}\n",
    )
    .expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/looks.gogo");
    assert_eq!(previewed(&mut program, "ui/looks.gogo", "name0"), (None, Some("Dot".to_string())), "no problem: a page");
    // The widgets show by name: Dot, Face, Size, Tick.
    let shown: Vec<(String, bool, Epx)> = in_preview(&mut program, "ui/looks.gogo", |_, host| {
        let mut shown: Vec<(String, bool, Epx)> = Vec::new();
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            for name in ["on0", "off0", "widget0", "also0", "host1", "widget1", "widget2", "also2", "on3", "off3", "widget3", "also3"] {
                let node: NodeId = host.ui.page.find(name).unwrap_or_else(|| panic!("the page has `{name}`"));
                shown.push((name.to_string(), host.ui.runtime.has(node, turbodot::gogo::runtime::SELECTED), rect(host.ui, node).h));
            }
        });
        shown
    })
    .expect("the file has a preview");
    let picked: Vec<&str> = shown.iter().filter(|(_, is_picked, _)| *is_picked).map(|(name, _, _)| name.as_str()).collect();
    assert_eq!(picked, ["on0", "on3"], "the first Radio picked, the first Check on: {shown:?}");
    assert!(shown.iter().all(|(_, _, tall)| *tall >= Epx(20.0)), "each shows whole: {shown:?}");
    // A `Run` sits in a Label or a Document only: the error on the widget's
    // top box names its own line, 5, not a line of the page made to show
    // the widgets, whose part for `Fine` holds that number.
    std::fs::write(folder.join("ui/odd.gogo"), "widget Fine {\n    Panel plate width=20, height=20\n}\nwidget Odd {\n    Run part\n}\n").expect("written");
    open(&mut program, "ui/odd.gogo");
    let (problem, words): (Option<String>, Option<String>) = previewed(&mut program, "ui/odd.gogo", "name0");
    assert!(problem.as_deref().is_some_and(|problem| problem.starts_with("ui/odd.gogo:5: error G2028: can't preview widget `Odd`: a `Run` sits inside")) && words.is_none(), "{problem:?}");
    // The same, on a box inside the widget: an error under the file's name.
    std::fs::write(folder.join("ui/deep.gogo"), "widget Deep {\n    Column inside {\n        Run part\n    }\n}\n").expect("written");
    open(&mut program, "ui/deep.gogo");
    let (problem, _): (Option<String>, Option<String>) = previewed(&mut program, "ui/deep.gogo", "name0");
    assert!(problem.as_deref().is_some_and(|problem| problem.starts_with("ui/deep.gogo:3: error G2028: can't preview widget `Deep`: a `Run` sits inside")), "{problem:?}");
}

/// A `widget` whose body is a `Menu` shows as it looks once it is opened, its
/// signals heard by nobody, the items it hides at first too.
///
/// Red when the preview says that an item with `on:activate=emit(…)` has none,
/// or shows a name and no menu.
#[test]
fn a_menu_shows_open() {
    let folder: PathBuf = project("menu_shows");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let menu: &str = include_str!("../ui/file_menu.gogo");
    std::fs::write(folder.join("ui/file_menu.gogo"), menu).expect("written");
    std::fs::write(folder.join("ui/look.gogo"), "style MenuLook for=Menu, background=#202226\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/file_menu.gogo");
    assert_eq!(previewed(&mut program, "ui/file_menu.gogo", "name0"), (None, Some("FileMenu".to_string())), "no problem: a page");
    let items: Vec<(String, RectEpx)> = in_preview(&mut program, "ui/file_menu.gogo", |_, host| {
        let mut items: Vec<(String, RectEpx)> = Vec::new();
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let ui: &PageUi = host.ui;
            items = ui.page.node_ids().filter(|node| ui.page.nodes[*node].kind == Kind::MenuItem).map(|node| (ui.text_of(node).unwrap_or_default().to_string(), rect(ui, node))).collect();
        });
        items
    })
    .expect("the file has a preview");
    assert_eq!(items.iter().map(|(words, _)| words.as_str()).collect::<Vec<_>>(), ["Show in Explorer", "Copy path", "New file", "New folder", "Rename", "Delete"]);
    assert!(items.iter().all(|(_, item)| item.h > Epx(15.0) && item.w > Epx(80.0)) && items.windows(2).all(|two| two[0].1.bottom() <= two[1].1.y), "one under another: {items:?}");
}

/// A widget's text that wraps wraps at the width the preview shows, as a
/// page's does: the list of a file's widgets pans down only.
///
/// Red when the list pans sideways too: a widget is then as wide as its
/// longest line, and a text that wraps shows as one line cut at the
/// preview's edge.
#[test]
fn a_widgets_wrapping_text_wraps_at_the_previews_width() {
    let folder: PathBuf = project("widget_wraps");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let words: String = "a few words that wrap ".repeat(20);
    std::fs::write(folder.join("ui/blurb.gogo"), format!("widget Blurb {{\n    Panel plate width=fill {{\n        Label about text=\"{words}\", wrap=true\n    }}\n}}\n")).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    open(&mut program, "ui/blurb.gogo");
    assert_eq!(previewed(&mut program, "ui/blurb.gogo", "name0"), (None, Some("Blurb".to_string())));
    let (list, about): (RectEpx, RectEpx) = in_preview(&mut program, "ui/blurb.gogo", |_, host| {
        let mut rects: Option<(RectEpx, RectEpx)> = None;
        host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
            let page = &host.ui.page;
            rects = Some((rect(host.ui, page.find("all").expect("the list")), rect(host.ui, page.find("widget0/about").expect("the widget's text"))));
        });
        rects.expect("a page shows")
    })
    .expect("the file has a preview");
    assert!(about.right() <= list.right(), "inside the preview's width: {about:?} in {list:?}");
    assert!(about.h > Epx(40.0), "on more than one line: {about:?}");
}

/// A size, a turn, a size class ("Layout"), a count of rows, "Longer text",
/// Reveal and a theme variant picked in one file's preview start the next
/// preview opened, and the next run's; a preview already open keeps its own. A
/// pick in a file with no theme variant keeps the variant picked.
///
/// Red when a new preview starts on the pane's size, upright, with 3 rows
/// or the texts as written, a pick in one preview changes another one
/// open, a next run forgets the picks, or a pick in a file with no theme
/// variant forgets the variant.
#[test]
fn a_new_preview_starts_as_the_last_was_picked() {
    let folder: PathBuf = project("preview_look");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    for (name, theme) in [("a", "$size = 10\ntheme dark { $size = 40 }\n"), ("b", "$size = 10\n")] {
        let text: String = format!("{theme}View {name} {{\n    Column width=fill {{\n        Label hello text=\"Hello\", height=$size\n        repeat tasks by $item.id {{\n            Label text=$item.title\n        }}\n    }}\n}}\n");
        std::fs::write(folder.join(format!("ui/{name}.gogo")), text).expect("written");
    }
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["ui/a.gogo"]}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data.clone()), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        read_to_the_end(&mut program);
        program
    };
    // How a file's preview tries its page: the page's screen, Phone,
    // Landscape, "10 rows" and "Longer text" lit, its made-up rows and its
    // Label's text.
    let tried = |program: &mut Program<AppState>, path: &str| -> ((Epx, Epx), [bool; 4], usize, Option<String>) {
        let text: Option<String> = previewed(program, path, "hello").1;
        in_preview(program, path, |_, host| {
            let lit: [bool; 4] = [host.ui.is_checked(PREVIEW.phone), host.ui.is_checked(PREVIEW.landscape), host.ui.is_checked(PREVIEW.ten_rows.node()), host.ui.is_checked(PREVIEW.longer_texts)];
            let mut seen: Option<((Epx, Epx), usize)> = None;
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| {
                let root: RectEpx = rect(host.ui, NodeId::new(0));
                let tasks: NodeId = host.ui.page.find("tasks").expect("the page has its repeat");
                seen = Some(((root.w, root.h), host.ui.rows(tasks).len()));
            });
            let (screen, rows) = seen.expect("a page shows");
            (screen, lit, rows, text)
        })
        .expect("the file has a preview")
    };
    // Whether the page of a's preview shows in its theme variant `dark`.
    let is_dark = |program: &mut Program<AppState>| -> bool {
        in_preview(program, "ui/a.gogo", |_, host| {
            let mut is_dark: bool = false;
            host.with_child_page(PREVIEW.page, |_: &mut FileOnlyPage, host| is_dark = rect(host.ui, host.ui.page.find("hello").expect("the page has its Label")).h > Epx(30.0));
            is_dark
        })
        .expect("the file has a preview")
    };
    let picked = ((Epx(915.0), Epx(412.0)), [true; 4], 10, Some("Héllöhé".to_string()));
    let mut program: Program<AppState> = start();
    assert_eq!(previewed(&mut program, "ui/a.gogo", "hello"), (None, Some("Hello".to_string())));
    let (screen, lit, rows, _) = tried(&mut program, "ui/a.gogo");
    assert!(screen != picked.0 && lit == [false; 4] && rows == 3, "a first run: the pane's size, upright, 3 rows");
    for (tool, t) in [(PREVIEW.phone, 2.0), (PREVIEW.landscape, 3.0), (PREVIEW.longer_texts, 4.0)] {
        let at: PointEpx = tool_at(&mut program, "ui/a.gogo", tool);
        tap_at(&mut program, at, t);
        frame(&mut program, 1.0 / 60.0);
    }
    pick_tool(&mut program, "ui/a.gogo", PREVIEW.sample_rows, PREVIEW.ten_rows, 5.0);
    assert_eq!(tried(&mut program, "ui/a.gogo"), picked, "picked in a's preview");
    let dark: NodeId = in_preview(&mut program, "ui/a.gogo", |_, host| host.ui.rows(PREVIEW.variants.node())[1]).expect("the file has a preview");
    pick_tool(&mut program, "ui/a.gogo", PREVIEW.variant, dark, 5.5);
    assert!(is_dark(&mut program), "dark picked in a's preview");
    let class = |program: &mut Program<AppState>, path: &str| in_preview(program, path, |_, host| host.ui.child_page_class(PREVIEW.page)).expect("the file has a preview");
    assert_eq!(class(&mut program, "ui/a.gogo"), None, "a first run: the class the size has");
    pick_tool(&mut program, "ui/a.gogo", PREVIEW.laid_out_as, PREVIEW.lots_of_space, 5.8);
    open(&mut program, "ui/b.gogo");
    assert_eq!(tried(&mut program, "ui/b.gogo"), picked, "b's new preview starts as a's was picked");
    assert_eq!(class(&mut program, "ui/b.gogo"), Some(ScreenClass::LotsOfSpace), "in the class picked too");
    let portrait: PointEpx = in_preview(&mut program, "ui/b.gogo", |_, host| rect(host.ui, PREVIEW.portrait).center()).expect("the file has a preview");
    tap_at(&mut program, portrait, 6.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(tried(&mut program, "ui/b.gogo").0, (Epx(412.0), Epx(915.0)), "b turned upright");
    assert_eq!(tried(&mut program, "ui/a.gogo"), picked, "a's preview keeps its own");
    let reveals = |program: &mut Program<AppState>| in_preview(program, "ui/a.gogo", |_, host| host.ui.is_checked(PREVIEW.reveal)).expect("the file has a preview");
    assert!(reveals(&mut program), "Reveal is on in a first run");
    open(&mut program, "ui/a.gogo");
    let reveal: PointEpx = tool_at(&mut program, "ui/a.gogo", PREVIEW.reveal);
    tap_at(&mut program, reveal, 7.0);
    let mut next: Program<AppState> = start();
    assert!(!reveals(&mut next), "a next run keeps Reveal off");
    let upright = ((Epx(412.0), Epx(915.0)), [true, false, true, true], 10, Some("Héllöhé".to_string()));
    assert_eq!(tried(&mut next, "ui/a.gogo"), upright, "a next run starts as picked last");
    assert_eq!(class(&mut next, "ui/a.gogo"), Some(ScreenClass::LotsOfSpace));
    assert!(is_dark(&mut next), "the variant picked in a, kept through a pick in b, which has none");
}

/// A `.gogo` file open at a start shows its page beside its text: the
/// file's page makes its preview however it was made.
///
/// Red when a file that comes back at a start has no preview.
#[test]
fn a_gogo_file_comes_back_with_its_page() {
    let folder: PathBuf = project("preview_back");
    let data: PathBuf = folder.parent().expect("a folder of the test's own").join("data");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the folder can be made");
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    std::fs::write(folder.join("ui/menu.gogo"), "View menu {\n    Label hello text=\"Back again\"\n}\n").expect("written");
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["ui/menu.gogo"]}}]}}"#, folder.display().to_string());
    std::fs::write(data.join("tabs.json"), tabs).expect("the file can be written");
    let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(data.clone()), ..Start::default() }).expect("the pages can be shown");
    frame(&mut program, 0.0);
    read_to_the_end(&mut program);
    assert!(is_preview_shown(&mut program, "ui/menu.gogo"));
    assert_eq!(previewed(&mut program, "ui/menu.gogo", "hello"), (None, Some("Back again".to_string())));
}

/// The icons of the rows of `rows` (a repeat of the page under the tabs)
/// that show, by each row's key: the rects of its Images that show, left
/// to right.
fn icons_in(ui: &PageUi, rows: impl turbodot::gogo::repeat::RepeatName) -> Vec<(String, Vec<RectEpx>)> {
    ui.rows(rows)
        .into_iter()
        .filter_map(|row| {
            let Some(ItemKey::Str(path)) = ui.runtime.item_key(&ui.page, row) else { return None };
            let mut icons: Vec<RectEpx> = ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Image).map(|node| rect(ui, node)).filter(|r| r.w > Epx::ZERO && r.h > Epx::ZERO).collect();
            icons.sort_by(|a, b| a.x.0.total_cmp(&b.x.0));
            Some((path.clone(), icons))
        })
        .collect()
}

/// The color the CPU's frame shows at `at` of `icon` (a 16-epx icon's
/// own units: 0 to 16).
#[cfg(target_os = "windows")]
fn icon_color(picture: &Picture, px: f32, icon: RectEpx, at: (f32, f32)) -> [u8; 3] {
    let [red, green, blue, _] = picture.at(((icon.x.0 + at.0) * px) as u32, ((icon.y.0 + at.1) * px) as u32);
    [red, green, blue]
}

/// The brightest color the CPU's frame shows in `area` (left, top, right,
/// bottom) of `icon`, in the icon's own units: for a thin line, whose
/// pixels are partly covered.
#[cfg(target_os = "windows")]
fn icon_brightest(picture: &Picture, px: f32, icon: RectEpx, area: [f32; 4]) -> [u8; 3] {
    let mut best: [u8; 3] = [0; 3];
    let (x0, y0, x1, y1) = (((icon.x.0 + area[0]) * px) as u32, ((icon.y.0 + area[1]) * px) as u32, ((icon.x.0 + area[2]) * px) as u32, ((icon.y.0 + area[3]) * px) as u32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let [red, green, blue, _] = picture.at(x, y);
            if u32::from(red) + u32::from(green) + u32::from(blue) > best.iter().map(|c| u32::from(*c)).sum::<u32>() {
                best = [red, green, blue];
            }
        }
    }
    best
}

/// Whether `color` is `hex` (`0xRRGGBB`) but for smoothing.
fn is_near(color: [u8; 3], hex: u32) -> bool {
    let want: [u8; 3] = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
    color.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 24)
}

/// Each file of the tree shows the icon of its kind beside its name, a
/// folder its arrow and its folder (the open folder and the arrow turned
/// down once opened), and a todo file the checked box once all of its
/// items are done. The open file's tab and its row in Ctrl+P show its
/// icon too. Checked in the pixels the CPU's first frame draws.
///
/// Red when an icon shows nothing (an SVG not carried as outlines, a row
/// that gives no picture), or another kind's.
#[cfg(target_os = "windows")]
#[test]
fn files_show_the_icon_of_their_kind_in_the_tree_the_tab_and_ctrl_p() {
    let folder: PathBuf = project("file_icons");
    std::fs::write(folder.join("menu.gogo"), "View menu {\n    Label hello text=\"Hi\"\n}\n").expect("written");
    std::fs::write(folder.join("todo-done.md"), "- DONE the base\n- DONE the roof\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    let px: f32 = program.px_per_epx().0;
    let rows = icons_in(tree_ui(&program), TREE.rows);
    let key = |path: &str| RowKey::File(path.to_string()).text();
    let of = |path: &str| rows.iter().find(|(p, _)| *p == key(path)).map(|(_, icons)| icons.clone()).unwrap_or_else(|| panic!("a row for {path}: {rows:?}"));
    let (gogo, docs, done) = (of("menu.gogo"), of("docs"), of("todo-done.md"));
    assert_eq!((gogo.len(), docs.len(), done.len()), (2, 2, 1), "a file its arrow's room and its icon, a folder its arrow and its icon, a todo file its icon");
    let picture: Picture = turbodot::debug_cpu_picture(&mut program).expect("the window is drawn");
    assert!(is_near(icon_color(&picture, px, gogo[1], (3.0, 8.0)), 0x8466E6), "the G of gogo's icon: {:?}", icon_color(&picture, px, gogo[1], (3.0, 8.0)));
    assert!(!is_near(icon_brightest(&picture, px, gogo[0], [8.0, 6.5, 10.5, 9.5]), 0x8E98A8), "no arrow beside a file: {:?}", icon_brightest(&picture, px, gogo[0], [8.0, 6.5, 10.5, 9.5]));
    assert!(is_near(icon_color(&picture, px, docs[1], (8.0, 10.0)), 0x7895BF), "the closed folder's front: {:?}", icon_color(&picture, px, docs[1], (8.0, 10.0)));
    // The arrow's ends: a closed folder's at the bottom left, an open
    // one's at the top left.
    const CLOSED_END: [f32; 4] = [5.75, 10.75, 7.25, 12.25];
    const OPEN_END: [f32; 4] = [3.75, 5.75, 5.25, 7.25];
    assert!(is_near(icon_brightest(&picture, px, docs[0], CLOSED_END), 0x8E98A8) && !is_near(icon_brightest(&picture, px, docs[0], OPEN_END), 0x8E98A8), "the arrow, gray, to the right: {:?}", icon_brightest(&picture, px, docs[0], CLOSED_END));
    assert!(is_near(icon_color(&picture, px, done[0], (2.5, 8.0)), 0x7A8494), "the checked box's frame, all items done: {:?}", icon_color(&picture, px, done[0], (2.5, 8.0)));

    // Opened: the folder opens, its arrow turns down.
    tap_file(&mut program, "docs", 2.0);
    frame(&mut program, 1.0 / 60.0);
    let docs: Vec<RectEpx> = icons_in(tree_ui(&program), TREE.rows).into_iter().find(|(p, _)| *p == key("docs")).expect("a row").1;
    let picture: Picture = turbodot::debug_cpu_picture(&mut program).expect("the window is drawn");
    assert!(is_near(icon_color(&picture, px, docs[1], (8.0, 10.0)), 0xA4B9D6), "the open folder's front: {:?}", icon_color(&picture, px, docs[1], (8.0, 10.0)));
    assert!(is_near(icon_brightest(&picture, px, docs[0], OPEN_END), 0x8E98A8) && !is_near(icon_brightest(&picture, px, docs[0], CLOSED_END), 0x8E98A8), "the arrow, down: {:?}", icon_brightest(&picture, px, docs[0], OPEN_END));

    // The file's tab, and its row in Ctrl+P.
    tap_file(&mut program, "menu.gogo", 3.0);
    frame(&mut program, 1.0 / 60.0);
    let title: PointEpx = tab_of(&program, "menu.gogo");
    let ui: &PageUi = content(&program);
    let tab_icon: RectEpx = (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.page.nodes[node.index()].kind == Kind::Image).map(|node| rect(ui, node)).find(|r| r.w == Epx(16.0) && (r.y.0 + r.h.0 / 2.0 - title.y.0).abs() < 4.0 && r.x.0 < title.x.0 && title.x.0 - r.x.0 < 120.0).expect("an icon left of the tab's name");
    let picture: Picture = turbodot::debug_cpu_picture(&mut program).expect("the window is drawn");
    assert!(is_near(icon_color(&picture, px, tab_icon, (3.0, 8.0)), 0x8466E6), "gogo's icon on the tab: {:?}", icon_color(&picture, px, tab_icon, (3.0, 8.0)));
    program.key(Key::Char('p'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program, 1.0 / 60.0);
    let found = icons_in(go_to_box(&program).expect("the box"), GO_TO.rows);
    let (_, icons) = found.iter().find(|(key, _)| project_and_path(key, Path::new("")).1 == "menu.gogo").unwrap_or_else(|| panic!("menu.gogo, opened last, in Ctrl+P: {found:?}"));
    let picture: Picture = turbodot::debug_cpu_picture(&mut program).expect("the window is drawn");
    assert!(is_near(icon_color(&picture, px, icons[0], (3.0, 8.0)), 0x8466E6), "gogo's icon in Ctrl+P: {:?}", icon_color(&picture, px, icons[0], (3.0, 8.0)));
}

/// An `.svg` that moves plays in its tab, from its start as the tab
/// opens: the picture is drawn again each frame, the slider and the
/// time in words follow, "Pause" holds it, and a press on the slider
/// shows that time. A still SVG has no such bar.
///
/// Red when an SVG that moves shows still, when "Pause" lets the clock
/// run, when the slider shows another time than the picture, or when the
/// tab asks for frames while it is paused.
#[test]
fn an_opened_svg_that_moves_plays_and_pauses_and_goes_to_a_time() {
    let folder: PathBuf = project("open_moving_svg");
    std::fs::write(folder.join("slide.svg"), SLIDING_SQUARE_SVG).expect("written");
    std::fs::write(folder.join("still.svg"), RED_SQUARE_SVG).expect("written");
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "still.svg", 2.0);
    assert_eq!(file_shows(&mut program, "still.svg").0, "picture");
    assert!(in_file(&mut program, "still.svg", |_, host| rect(host.ui, FILE.picture_bar).h) == Epx::ZERO, "a still SVG has no bar");
    tap_file(&mut program, "slide.svg", 3.0);
    assert_eq!(file_shows(&mut program, "slide.svg").0, "picture");
    // The seconds the clock shows, what the button says, and the color
    // at the left and at the right of the picture, half way down: the
    // square is 128 of the picture's 256 wide, and goes from the left
    // to the right in 2 s, and back.
    let shown = |program: &mut Program<AppState>| -> (f32, String, [u8; 3], [u8; 3]) {
        let (words, button, left, right): (String, String, [u8; 3], [u8; 3]) = in_file(program, "slide.svg", |_, host| {
            assert!(rect(host.ui, FILE.picture_bar).h > Epx::ZERO, "the bar shows");
            let (size, rgba) = host.ui.debug_picture(FILE.picture).expect("the picture the page gave its Surface");
            assert_eq!((size.w, size.h), (256, 256));
            let color = |x: usize| -> [u8; 3] { std::array::from_fn(|channel| rgba[(60 * 256 + x) * 4 + channel]) };
            (host.ui.text_of(FILE.picture_at.node()).unwrap_or_default().to_string(), host.ui.text_of(FILE.play_pause.node()).unwrap_or_default().to_string(), color(20), color(236))
        });
        assert!(words.ends_with(" s of 4.0 s, then again"), "{words}");
        let seconds: f32 = words.split(' ').next().and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("a time first: {words}"));
        (seconds, button, left, right)
    };
    let (started, button, _, _) = shown(&mut program);
    assert!(started < 1.0 && button == "Pause", "it plays from its start: {started} s, {button}");
    for _ in 0..60 {
        assert!(frame(&mut program, 1.0 / 60.0), "a playing picture asks for the next frame");
    }
    let (later, _, _, _) = shown(&mut program);
    assert!((later - started - 1.0).abs() < 0.15, "a second of frames is a second of the picture: {started} s, then {later} s");
    // Paused: the clock stands, and no frame is asked for.
    let pause: PointEpx = in_file(&mut program, "slide.svg", |_, host| rect(host.ui, FILE.play_pause).center());
    tap_at(&mut program, pause, 5.0);
    let (paused, button, _, _) = shown(&mut program);
    assert_eq!(button, "Play");
    for _ in 0..30 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert_eq!(shown(&mut program).0, paused, "paused, the time stays");
    assert!(!in_file(&mut program, "slide.svg", |file, host| turbodot::Page::needs_frames(&*file, host.app)), "and the tab asks for no frame");
    // A press on the slider's middle: 2 s of 4, the square at the right.
    let middle: PointEpx = in_file(&mut program, "slide.svg", |_, host| rect(host.ui, FILE.picture_time).center());
    tap_at(&mut program, middle, 6.0);
    let (at, button, left, right) = shown(&mut program);
    assert!((at - 2.0).abs() < 0.15 && button == "Play", "the slider's middle is half the time, and it stays paused: {at} s, {button}");
    assert!(is_near(right, 0xFA1414) && !is_near(left, 0xFA1414), "at 2 s the square is at the right: left {left:?}, right {right:?}");
    // The slider's left end: the start, the square at the left.
    let slider: RectEpx = in_file(&mut program, "slide.svg", |_, host| rect(host.ui, FILE.picture_time));
    tap_at(&mut program, PointEpx::new(slider.x.0 + 1.0, slider.y.0 + slider.h.0 / 2.0), 7.0);
    let (at, _, left, right) = shown(&mut program);
    assert!(at < 0.15 && is_near(left, 0xFA1414) && !is_near(right, 0xFA1414), "at its start the square is at the left: {at} s, left {left:?}, right {right:?}");
    // "Play" goes on from there.
    tap_at(&mut program, pause, 8.0);
    for _ in 0..30 {
        frame(&mut program, 1.0 / 60.0);
    }
    let (at, button, _, _) = shown(&mut program);
    assert!(at > 0.3 && button == "Pause", "{at} s, {button}");
}

/// An `.svg` opened from a project shows drawn, as a program draws it, its
/// longer side 256 at least (an icon of 16 shows 16 times larger). One in
/// a program's `assets/` shows over it, just under its tab, how it is
/// imported: a line for each setting that applies, as `assets.toml`
/// writes it, what it does, and its source, the `assets.toml` line (a
/// path from the project's folder, a link to that file) or TurboDot's
/// default. One drawn as outlines has no `loading` or `load_group`: no
/// picture loader decodes it. A sound shows that no setting is used for
/// it yet. One the import refuses shows why, with its line and code.
///
/// Red when an SVG shows as its text, its settings show without where
/// they come from, under the picture or taller than their words (the
/// picture lower down, in the frame it opens), one drawn as outlines lists
/// settings it doesn't use, or a sound shows none.
#[test]
fn an_opened_svg_shows_drawn_with_its_import_settings() {
    let folder: PathBuf = project("open_svg");
    std::fs::create_dir_all(folder.join("assets/icons")).expect("the folder can be made");
    std::fs::create_dir_all(folder.join("assets/sounds")).expect("the folder can be made");
    std::fs::write(folder.join("assets/assets.toml"), "loading = \"lazy\"\n\n[[rule]]\nfiles = \"icons/*.svg\"\nloading = \"eager\"\n\n[file.\"icons/kept.svg\"]\nsvg = \"picture\"\n").expect("written");
    std::fs::write(folder.join("assets/icons/dot.svg"), RED_SQUARE_SVG).expect("written");
    std::fs::write(folder.join("assets/icons/kept.svg"), RED_SQUARE_SVG).expect("written");
    // Not UTF-8: no text.
    std::fs::write(folder.join("assets/sounds/coin.mp3"), [0xFF, 0xFB, 0x90, 0x64, 0x00]).expect("written");
    std::fs::write(folder.join("blurred.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\">\n<defs><filter id=\"b\"><feGaussianBlur stdDeviation=\"1\"/></filter></defs>\n<rect width=\"8\" height=\"8\" filter=\"url(#b)\"/>\n</svg>\n").expect("written");
    let mut program: Program<AppState> = opened(&folder);
    tap_file(&mut program, "assets", 2.0);
    read_to_the_end(&mut program);
    tap_file(&mut program, "assets/icons", 3.0);
    read_to_the_end(&mut program);
    tap_file(&mut program, "assets/icons/dot.svg", 4.0);
    assert_eq!(file_shows(&mut program, "assets/icons/dot.svg").0, "picture");
    let (side, picture, shown, settings): (RectEpx, RectEpx, RectEpx, Option<String>) = in_file(&mut program, "assets/icons/dot.svg", |_, host| (rect(host.ui, FILE.asset_side), rect(host.ui, FILE.picture), rect(host.ui, FILE.import_settings), host.ui.source_of(FILE.import_settings).filter(|_| rect(host.ui, FILE.import_settings).h > Epx::ZERO).map(str::to_string)));
    assert_eq!((picture.w, picture.h), (Epx(256.0), Epx(256.0)), "16 times its own 16");
    assert!(shown.y + shown.h <= picture.y && shown.y - side.y <= Epx(16.5), "the settings over the picture, at the pane's top: pane {side:?}, settings {shown:?}, picture {picture:?}");
    // The pane's `spacing=12` between them: the settings as tall as their
    // two lines, not their `max_height=300`.
    assert!((picture.y - (shown.y + shown.h + Epx(12.0))).0.abs() < 0.01 && shown.h < Epx(100.0), "the picture right under the settings: settings {shown:?}, picture {picture:?}");
    let settings: String = settings.expect("its import settings show");
    assert_eq!(settings, "**Import settings**\n\n`svg = \"outlines\"` # drawn from its shapes in the frame that shows it, sharp at any size; `loading` and `load_group` don't apply. Source: TurboDot's default\n\n", "drawn as outlines: no scales, nothing a picture loader uses");
    tap_file(&mut program, "assets/icons/kept.svg", 4.2);
    assert_eq!(file_shows(&mut program, "assets/icons/kept.svg").0, "picture");
    let kept: Option<String> = in_file(&mut program, "assets/icons/kept.svg", |_, host| host.ui.source_of(FILE.import_settings).filter(|_| rect(host.ui, FILE.import_settings).h > Epx::ZERO).map(str::to_string));
    let kept: String = kept.expect("its import settings show");
    for line in [
        "`svg = \"picture\"` # drawn into pixels by the build, at each size of `picture_scales`. Source: [/assets/assets.toml:8](/assets/assets.toml)\n",
        "`picture_scales = [1, 2]` # the sizes the build draws it at, times the SVG's own size. Source: TurboDot's default\n",
        "`loading = \"eager\"` # ready in the first frame that shows it, never late. Source: [/assets/assets.toml:5](/assets/assets.toml)\n",
        "`load_group = \"\"` # in no load group. Source: TurboDot's default\n",
    ] {
        assert!(kept.contains(line), "each source a path from the project's folder, a link to the file; `\"\"` as `assets.toml` writes no group: {line} in {kept}");
    }
    tap_file(&mut program, "assets/sounds", 4.5);
    read_to_the_end(&mut program);
    tap_file(&mut program, "assets/sounds/coin.mp3", 4.7);
    let (kind, words) = file_shows(&mut program, "assets/sounds/coin.mp3");
    assert!(kind == "note" && words.starts_with("MP3 file"), "{kind}: {words}");
    let sound: Option<String> = in_file(&mut program, "assets/sounds/coin.mp3", |_, host| host.ui.source_of(FILE.import_settings).filter(|_| rect(host.ui, FILE.import_settings).h > Epx::ZERO).map(str::to_string));
    assert!(sound.as_deref().is_some_and(|words| words.contains("No setting is used for a sound yet")), "{sound:?}");
    tap_file(&mut program, "blurred.svg", 5.0);
    let (kind, words) = file_shows(&mut program, "blurred.svg");
    assert!(kind == "note" && words.contains("Cannot show picture `blurred.svg`.\nblurred.svg:3: error A0002:"), "{words}");
}
