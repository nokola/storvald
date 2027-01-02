//! Ctrl+F pressed again: the box over a project's tree that finds words in all
//! files of the project.

use crate::guests::{FILE, in_file, let_go_pane_over, open_and_keep, pane_of, read, two_projects};
use crate::place;

use std::path::PathBuf;

use place::*;
use storvald::AppState;
use storvald::pane_kind::{TREE_PATH, guest_path};
use storvald::project_page::ProjectPage;
use storvald::shell_page::ShellPage;
use storvald::side_rows::{List, RowKey};
use storvald::terminal::terminal_path;
use storvald::ui::project_page::Pane;
use turbodot::gogo::{Key, Mods, NodeId, NodeName, PointEpx, RectEpx, Side};
use turbodot::prelude::{Epx, ItemKey, PageUi};
use turbodot::{Program, WindowId};

const CTRL_SHIFT: Mods = Mods { ctrl: true, shift: true, ..Mods::NONE };

/// A project with a few files that say "moon", and one that git ignores.
fn with_moons(name: &str) -> (Place, Program<AppState>) {
    let place: Place = Place::new(name, &[]);
    std::fs::create_dir_all(place.folder.join("src")).expect("the folder can be made");
    let long: String = (1..=200).map(|line| format!("line {line}{}\n", if line == 150 { ", a Moon and a moon" } else { "" })).collect();
    for (file, text) in [
        ("plan.txt", "to the moon\nand back\nMOON again\n"),
        ("readme.md", "# Rover\n\nIt drives.\n\n- One\n- On the **moon** alone\n"),
        ("src/lander.rs", long.as_str()),
        ("secret.log", "moon\n"),
        (".gitignore", "*.log\n"),
    ] {
        std::fs::write(place.folder.join(file), text).expect("the file can be written");
    }
    let program: Program<AppState> = place.start_and_look();
    (place, program)
}

fn press(program: &mut Program<AppState>, key: Key, mods: Mods) {
    program.key(key, mods);
    frames(program);
}

fn type_words(program: &mut Program<AppState>, words: &str) {
    for letter in words.chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frames(program);
}

/// Frames until the search has ended, then the files it found with their lines.
#[track_caller]
fn found(program: &mut Program<AppState>) -> Vec<(String, Vec<u32>)> {
    frames(program);
    until(program, |program| !page(program).is_finding_in_files());
    frames(program);
    page(program).lines_found()
}

fn of(files: &[(&str, &[u32])]) -> Vec<(String, Vec<u32>)> {
    files.iter().map(|(path, lines)| (path.to_string(), lines.to_vec())).collect()
}

/// The words in the box, and whether it has the keyboard.
fn in_box(program: &Program<AppState>) -> (String, bool) {
    let ui: &PageUi = tree_ui(program);
    (ui.text_of(TREE.find_words).unwrap_or_default().to_string(), ui.input.focused() == Some(TREE.find_words))
}

/// Whether the lines found show, and whether the tree does.
fn shown_sides(program: &Program<AppState>) -> (bool, bool) {
    (is_shown_in_tree(program, TREE.found_side), is_shown_in_tree(program, TREE.lists))
}

/// Presses the row `key` of the lines found (`12:src/main.rs`).
#[track_caller]
fn tap_found(program: &mut Program<AppState>, key: &str) {
    let ui: &PageUi = tree_ui(program);
    let row: NodeId = ui.row_for_key(TREE.found, &ItemKey::from(key)).unwrap_or_else(|| panic!("no row `{key}`"));
    let rect: RectEpx = tree_rect(program, row);
    assert!(rect.h > Epx::ZERO, "{key} shows");
    tap_at(program, PointEpx { x: rect.x + Epx(60.0), y: rect.y + rect.h / 2.0 });
    frames(program);
}

/// The words selected in the open file at `path`.
fn selected(program: &mut Program<AppState>, path: &str, doc: NodeId) -> String {
    in_file(program, path, |_, host| host.ui.runtime.selected_source(doc).unwrap_or_default().to_string())
}

fn does_hint_show(program: &Program<AppState>, path: &str) -> bool {
    is_shown(program, PROJECT.open_files.at(pane_of(program, path)).find_hint)
}

/// Ctrl+F in a file, a word, and Ctrl+F again: the box over the tree has the word
/// and the keyboard, and the lines with it take the tree's place, but those of a
/// file that git ignores. A press on one opens its file with the word selected
/// and in view, and the box keeps the lines. Esc shows the tree as it was, Esc
/// again leads back to the file.
///
/// Red when the second Ctrl+F stays in the file or loses the word, when a line is
/// missing or shows at its file's top, or when Esc leaves the tree away.
#[test]
fn ctrl_f_again_finds_in_all_files() {
    let (_place, mut program) = with_moons("find_all");
    tap(&mut program, &RowKey::File("src".to_string()));
    // The row pressed has the keyboard, and the file is the pane in use.
    open_and_keep(&mut program, "plan.txt");
    let scrolled = |program: &Program<AppState>| (tree_ui(program).is_opened(TREE.lists, &ItemKey::from(&RowKey::File("src".to_string()))), row_rect(program, &RowKey::File("plan.txt".to_string())));
    let before: (bool, RectEpx) = scrolled(&program);
    assert_eq!(shown_sides(&program), (false, true));

    press(&mut program, Key::Char('f'), Mods::CTRL);
    assert!(in_file(&mut program, "plan.txt", |file, _| file.is_finding()));
    type_words(&mut program, "moon");
    assert_eq!(in_box(&program), (String::new(), false));
    press(&mut program, Key::Char('f'), Mods::CTRL);
    assert_eq!(found(&mut program), of(&[("plan.txt", &[1, 3]), ("readme.md", &[6]), ("src/lander.rs", &[150])]));
    assert_eq!((in_box(&program), shown_sides(&program)), (("moon".to_string(), true), (true, false)));
    assert_eq!(tree_ui(&program).text_of(TREE.found_count), Some("4 lines in 3 files"));

    tap_found(&mut program, "150:src/lander.rs");
    read(&mut program, "src/lander.rs");
    assert_eq!((selected(&mut program, "src/lander.rs", FILE.code), page(&program).temporary_files()), ("Moon".to_string(), ["src/lander.rs".to_string()].as_slice()), "in the tab for a look");
    let is_in_view: bool = in_file(&mut program, "src/lander.rs", |_, host| host.ui.scroll_of(FILE.code).y > Epx(1000.0));
    assert!(is_in_view && shown_sides(&program) == (true, false), "the lines stay");

    assert!(program.back());
    frames(&mut program);
    assert_eq!((in_box(&program), shown_sides(&program), scrolled(&program)), ((String::new(), true), (false, true), before), "the tree as it was");
    assert!(program.back());
    frames(&mut program);
    assert_eq!(content(&program).picked_tab(PROJECT.panes), Some(Pane::File(ItemKey::from("plan.txt"))), "where the keys were pressed");
    assert!(in_file(&mut program, "plan.txt", |_, host| host.ui.input.focused().is_some()) && !in_box(&program).1, "with the keyboard");
}

/// The find bar's button leads to the box too, with the words typed in the bar. In
/// a narrow pane the bar has no room for it, and keeps its cross in view.
///
/// Red when the button loses the words, or pushes the cross out of the pane.
#[test]
fn a_find_bar_has_a_button_for_all_files() {
    let (_place, mut program) = with_moons("find_button");
    open_and_keep(&mut program, "plan.txt");
    in_file(&mut program, "plan.txt", |_, host| host.focus(FILE.code));
    press(&mut program, Key::Char('f'), Mods::CTRL);
    type_words(&mut program, "back");
    let bar = |program: &mut Program<AppState>| in_file(program, "plan.txt", |_, host| [FILE.find.more.node(), FILE.find.close.node(), FILE.code].map(|node| host.ui.layout().expect("laid out").rect(node)));
    let [button, _, _] = bar(&mut program);
    tap_at(&mut program, button.center());
    assert_eq!((found(&mut program), in_box(&program)), (of(&[("plan.txt", &[2])]), ("back".to_string(), true)));

    drag_bar_of(&mut program, PROJECT.side_pane, Epx(360.0));
    let [button, cross, text] = bar(&mut program);
    assert!(button.w == Epx::ZERO && cross.w > Epx::ZERO && cross.right() <= text.right(), "{button:?} {cross:?} {text:?}");
}

/// The words selected in a file go along with Ctrl+Shift+F. Down picks a line in
/// the box, and Enter goes there: the file has the keyboard. A Markdown file
/// shows the words where they read. The next Ctrl+Shift+F finds the same lines.
///
/// Red when a person has to take the mouse to go to a line, or a Markdown file
/// opens at its top.
#[test]
fn the_keyboard_alone_leads_to_a_line() {
    let (_place, mut program) = with_moons("find_keys");
    press(&mut program, Key::Char('f'), CTRL_SHIFT);
    type_words(&mut program, "on the moon");
    assert_eq!(found(&mut program), of(&[]), "the signs of Markdown lie between");
    assert_eq!(tree_ui(&program).text_of(TREE.found_count), Some("No results"));
    press(&mut program, Key::Char('a'), Mods::CTRL);
    type_words(&mut program, "moon");
    assert_eq!(found(&mut program).len(), 3);
    for _ in 0..5 {
        press(&mut program, Key::Down, Mods::NONE);
    }
    assert!(in_box(&program).1, "the box keeps the keyboard");
    press(&mut program, Key::Enter, Mods::NONE);
    read(&mut program, "readme.md");
    frames(&mut program);
    assert_eq!(selected(&mut program, "readme.md", FILE.markdown), "moon");
    assert!(in_file(&mut program, "readme.md", |_, host| host.ui.input.focused().is_some()) && !in_box(&program).1, "the file has the keyboard");

    press(&mut program, Key::Char('f'), CTRL_SHIFT);
    assert_eq!((found(&mut program).len(), in_box(&program)), (3, ("moon".to_string(), true)));
}

/// A terminal has nothing to find in: Ctrl+F says there where the next one leads,
/// for a few seconds, and the next one goes there. The shell hears none of it. A
/// program that fills the screen hears its Ctrl+F.
///
/// Red when Ctrl+F does nothing anybody sees, when the hint stays for good, or
/// when an editor no longer turns its page.
#[test]
fn ctrl_f_in_a_terminal_says_where_the_next_one_leads() {
    let (place, mut program) = with_moons("find_terminal");
    tap(&mut program, &RowKey::NewTerminal);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    frames(&mut program);
    let shell: ConsoleProgram = place.programs.console(0);
    let path: String = terminal_path(0);
    shell.take_heard();
    assert!(!does_hint_show(&program, &path));
    press(&mut program, Key::Char('f'), Mods::CTRL);
    assert!(does_hint_show(&program, &path) && !in_box(&program).1);
    for _ in 0..300 {
        frame(&mut program);
    }
    assert!(!does_hint_show(&program, &path), "its time is over");
    press(&mut program, Key::Char('f'), Mods::CTRL);
    assert!(does_hint_show(&program, &path) && !in_box(&program).1, "the first one again");
    press(&mut program, Key::Char('f'), Mods::CTRL);
    assert!(!does_hint_show(&program, &path) && in_box(&program).1);
    assert_eq!(shell.take_heard(), "", "the shell heard nothing");
    assert!(program.back());
    frames(&mut program);

    shell.write("\x1b[?1049h\x1b[Hfull");
    until(&mut program, |program| program.app().terminals[0].text().contains("full"));
    press(&mut program, Key::Char('f'), Mods::CTRL);
    assert!(!does_hint_show(&program, &path) && shell.take_heard().contains('\u{6}'), "an editor's own key");
}

/// A picture has nothing to type in. After a press on it nothing has the keyboard,
/// so Ctrl+F shows the hint over it: as its row in the tree was pressed, and as the
/// person comes back from the box. The same with two projects side by side.
///
/// Red when the box keeps the keyboard after a press on the picture: one Ctrl+F
/// then leads to all files with no hint (docs/todo-claude.md/CL118).
#[test]
fn ctrl_f_over_a_picture_shows_the_hint_each_time() {
    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#f00"/></svg>"##;
    let (place, rover, mut program) = two_projects("find_picture_file", &[("moon.svg", SVG)]);
    tap(&mut program, &RowKey::File("moon.svg".to_string()));
    read(&mut program, "moon.svg");
    let twice = |program: &mut Program<AppState>, when: &str| {
        press(program, Key::Char('f'), Mods::CTRL);
        assert!(does_hint_show(program, "moon.svg") && !in_box(program).1, "{when}: the first says where the next leads");
        press(program, Key::Char('f'), Mods::CTRL);
        assert!(!does_hint_show(program, "moon.svg") && in_box(program).1, "{when}: the next goes there");
    };
    twice(&mut program, "from its row");
    for when in ["after a press on it", "after another", "beside another project"] {
        if when == "beside another project" {
            assert!(program.with_page(|_: &mut ShellPage, host| {
                let [moon, rover]: [NodeId; 2] = [&place.folder, &rover].map(|folder| host.ui.row_for_key(SHELL.top, &ItemKey::Str(folder.display().to_string())).expect("its pane"));
                assert!(host.ui.move_pane_beside(rover, moon, Side::Right));
            }));
            show_project(&mut program, &place.folder);
            assert_eq!(program.app().tabs.shown.len(), 2);
        }
        let picture: PointEpx = rect(&program, PROJECT.open_files.at(pane_of(&program, "moon.svg")).content).center();
        tap_at(&mut program, picture);
        frames(&mut program);
        assert!(!in_box(&program).1, "the box let go of the keyboard");
        twice(&mut program, when);
    }
}

/// The lines follow the files: one that is saved, one that comes, one that goes,
/// and what is typed and not saved. A file the person folded stays folded.
///
/// Red when a line that is gone still shows, or when each save unfolds all.
#[test]
fn the_lines_found_follow_the_files() {
    let (place, mut program) = with_moons("find_follows");
    press(&mut program, Key::Char('f'), CTRL_SHIFT);
    type_words(&mut program, "moon");
    assert_eq!(found(&mut program).len(), 3);
    let is_open = |program: &Program<AppState>, path: &str| tree_ui(program).is_opened(TREE.found, &ItemKey::from(format!(":{path}").as_str()));
    tap_found(&mut program, ":plan.txt");
    assert!(!is_open(&program, "plan.txt") && is_open(&program, "readme.md"));

    let changed = |program: &mut Program<AppState>, paths: &[&str]| {
        let paths: Vec<PathBuf> = paths.iter().map(|path| place.folder.join(path)).collect();
        assert!(program.with_child_page(shown_box(program), |page: &mut ProjectPage, host| turbodot::Page::files_changed(page, host, &paths)));
    };
    std::fs::write(place.folder.join("plan.txt"), "one moon\n").expect("written");
    std::fs::write(place.folder.join("new.txt"), "\na new moon\n").expect("written");
    std::fs::remove_file(place.folder.join("readme.md")).expect("deleted");
    changed(&mut program, &["plan.txt", "new.txt", "readme.md"]);
    assert_eq!(found(&mut program), of(&[("new.txt", &[2]), ("plan.txt", &[1]), ("src/lander.rs", &[150])]));
    assert!(!is_open(&program, "plan.txt") && is_open(&program, "new.txt"), "folded as it was");

    // Typed, and not saved yet.
    tap_found(&mut program, "2:new.txt");
    read(&mut program, "new.txt");
    in_file(&mut program, "new.txt", |_, host| host.focus(FILE.code));
    type_words(&mut program, "sun");
    press(&mut program, Key::Char('f'), CTRL_SHIFT);
    press(&mut program, Key::Char('a'), Mods::CTRL);
    type_words(&mut program, "new sun");
    assert_eq!(found(&mut program), of(&[("new.txt", &[2])]));
}

/// A tree that is hidden shows for the box, and is hidden again when Esc leads
/// back.
#[test]
fn the_box_shows_a_hidden_tree() {
    let (_place, mut program) = with_moons("find_hidden");
    open_and_keep(&mut program, "plan.txt");
    let button: PointEpx = rect(&program, PROJECT.tree_button).center();
    tap_at(&mut program, button);
    frames(&mut program);
    in_file(&mut program, "plan.txt", |_, host| host.focus(FILE.code));
    assert!(!is_shown(&program, PROJECT.side_pane));
    press(&mut program, Key::Char('f'), CTRL_SHIFT);
    assert!(is_shown(&program, PROJECT.side_pane) && in_box(&program).1);
    assert!(program.back());
    frames(&mut program);
    assert!(!is_shown(&program, PROJECT.side_pane), "hidden as it was");
}

/// The tree of a project that is a guest in another project's page finds in its
/// own project's files, and opens them beside it.
///
/// Red when its box stays empty, or lists files of the project around it.
#[test]
fn a_guest_tree_finds_in_its_own_project() {
    let (place, mut program) = with_moons("find_guest");
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    std::fs::write(rover.join("other.txt"), "moon\n").expect("written");
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let _: WindowId = let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    let guest: String = guest_path(&place.folder, TREE_PATH);
    let in_guest = |program: &Program<AppState>| -> PageUiOfGuest { PageUiOfGuest { pane: pane_of(program, &guest) } };
    let at: PageUiOfGuest = in_guest(&program);
    let field: PointEpx = at.ui(&program).layout().expect("laid out").rect(TREE.find_words).center();
    tap_at(&mut program, field);
    press(&mut program, Key::Char('f'), Mods::CTRL);
    type_words(&mut program, "moon");
    until(&mut program, |program| at.ui(program).text_of(TREE.found_count) == Some("4 lines in 3 files"));
    frames(&mut program);
    let row: NodeId = at.ui(&program).row_for_key(TREE.found, &ItemKey::from("150:src/lander.rs")).expect("its row");
    let row: RectEpx = at.ui(&program).layout().expect("laid out").rect(row);
    tap_at(&mut program, PointEpx { x: row.x + Epx(60.0), y: row.y + row.h / 2.0 });
    frames(&mut program);
    let file: String = guest_path(&place.folder, "src/lander.rs");
    assert_eq!(page(&program).open_files(), [guest.clone(), file.clone()]);
    read(&mut program, &file);
    assert_eq!(selected(&mut program, &file, FILE.code), "Moon");
}

/// The pane of a tree that is a guest in the project whose tab shows.
struct PageUiOfGuest {
    pane: NodeId,
}

impl PageUiOfGuest {
    fn ui<'a>(&self, program: &'a Program<AppState>) -> &'a PageUi {
        program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(self.pane).content]).expect("the tree's page")
    }
}

/// The box, the lines found and the hint over a terminal, as they are drawn.
///
/// Ignored unless asked for: it needs a GPU adapter. The pictures are
/// `target/pictures/find_in_files*.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_lines_found_are_drawn() {
    let (place, mut program) = with_moons("find_picture");
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let pictures: &std::path::Path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    let draw = |program: &mut Program<AppState>, name: &str| {
        gpu.draw_program(program).expect("the page is drawn").save_png(&pictures.join(name)).expect("the picture is saved");
    };
    draw(&mut program, "find_in_files_empty.png");
    open_and_keep(&mut program, "plan.txt");
    press(&mut program, Key::Char('f'), Mods::CTRL);
    type_words(&mut program, "moon");
    draw(&mut program, "find_in_files_first.png");
    press(&mut program, Key::Char('f'), Mods::CTRL);
    found(&mut program);
    tap_found(&mut program, "150:src/lander.rs");
    read(&mut program, "src/lander.rs");
    frames(&mut program);
    draw(&mut program, "find_in_files.png");
    assert!(program.back());
    frames(&mut program);
    tap(&mut program, &RowKey::List(List::Files));
    tap(&mut program, &RowKey::NewTerminal);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    place.programs.console(0).write("$ cargo run\r\nHello\r\n$ ");
    until(&mut program, |program| program.app().terminals[0].text().contains("Hello"));
    press(&mut program, Key::Char('f'), Mods::CTRL);
    draw(&mut program, "find_in_files_hint.png");
}
