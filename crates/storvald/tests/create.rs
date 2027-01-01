//! The tab "Create" of a project (`storvald::create_page`): the row that opens
//! it, the things under its field, and the chat that takes its place. With no
//! window and no `claude` (`place`).

use crate::guests::{let_go_pane_over, open_and_keep, pane_of, tap_in_guest_tree};
use crate::place;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use place::*;
use storvald::AppState;
use storvald::pane_kind::{CREATE_PATH, TREE_PATH, guest_path};
use storvald::project_page::ProjectPage;
use storvald::sessions::chat_path;
use storvald::side_rows::RowKey;
use storvald::ui::{chat_page, create_page, project_page, project_tree_page};
use turbodot::Program;
use turbodot::gogo::{Key, Mods, NodeId, NodeName};
use turbodot::prelude::{Epx, ItemKey, PageUi, RectEpx};

const PROJECT: project_page::Names = project_page::NAMES;
const CREATE: create_page::Names = create_page::NAMES;
const TREE: project_tree_page::Names = project_tree_page::NAMES;

/// The page in the pane at `path` of the project whose tab shows.
fn page_in<'a>(program: &'a Program<AppState>, path: &str) -> &'a PageUi {
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane_of(program, path)).content]).expect("its page")
}

fn press_node(program: &mut Program<AppState>, path: &str, node: NodeId) {
    let at: RectEpx = page_in(program, path).layout().expect("laid out").rect(node);
    assert!(at.h > Epx::ZERO, "it shows");
    tap_at(program, at.center());
    frames(program);
}

/// Presses the thing called `name` in the tab "Create" at `path`.
#[track_caller]
fn press_thing(program: &mut Program<AppState>, path: &str, name: &str) {
    let ui: &PageUi = page_in(program, path);
    let row: NodeId = ui.rows(CREATE.top_things).into_iter().chain(ui.rows(CREATE.other_things)).find(|row| ui.row_key(*row) == Some(&ItemKey::from(name))).unwrap_or_else(|| panic!("no thing `{name}`: {:?}", things(program, path)));
    press_node(program, path, row);
}

/// What shows under the field, from the top down: the title of a list, then the
/// names of its things, for both lists.
fn things(program: &Program<AppState>, path: &str) -> Vec<String> {
    let ui: &PageUi = page_in(program, path);
    let name_of = |row: NodeId| if let Some(ItemKey::Str(name)) = ui.row_key(row) { name.clone() } else { panic!("a thing with no name") };
    let places: [Epx; 4] = [CREATE.top_kind.node(), ui.rows(CREATE.top_things)[0], CREATE.other_kind.node(), ui.rows(CREATE.other_things)[0]].map(|node| ui.layout().expect("laid out").rect(node).y);
    assert!(places.is_sorted() && places[0] < places[3], "from the top down: {places:?}");
    let list = |title: NodeId, rows: Vec<NodeId>| std::iter::once(ui.text_of(title).unwrap_or_default().to_string()).chain(rows.into_iter().map(name_of)).collect::<Vec<String>>();
    [list(CREATE.top_kind.node(), ui.rows(CREATE.top_things)), list(CREATE.other_kind.node(), ui.rows(CREATE.other_things))].concat()
}

/// What the field says.
fn words(program: &Program<AppState>, path: &str) -> String {
    page_in(program, path).text_of(CREATE.words).unwrap_or_default().to_string()
}

fn type_words(program: &mut Program<AppState>, words: &str) {
    for letter in words.chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frames(program);
}

/// The row that is picked in the tree.
fn picked_row(program: &Program<AppState>) -> Option<RowKey> {
    tree_ui(program).selected_keys(TREE.lists).first().and_then(RowKey::of)
}

/// From an open project, three presses have Claude make a level: "+ Create",
/// "Level", "Start with Claude". The chat is where the tab "Create" was, with the
/// keyboard, and the other tabs are as they were.
///
/// Red when a press on a thing starts at once, when an empty "Create" stays
/// behind, or when the chat takes the place of a file.
#[test]
fn a_thing_started_in_create_is_a_chat_in_its_place() {
    let place: Place = Place::new("create", &["a.txt", "b.txt"]);
    let mut program: Program<AppState> = place.start_and_look();
    open_and_keep(&mut program, "a.txt");
    tap(&mut program, &RowKey::Create);
    frames(&mut program);
    // Another file, only looked at, and Create once more: one tab, not two.
    tap(&mut program, &RowKey::File("b.txt".to_string()));
    frames(&mut program);
    tap(&mut program, &RowKey::Create);
    frames(&mut program);
    assert_eq!((page(&program).open_files(), page(&program).temporary_files()), (["a.txt", CREATE_PATH, "b.txt"].map(String::from).as_slice(), ["b.txt".to_string()].as_slice()));
    assert_eq!(picked_row(&program), Some(RowKey::Create));
    assert_eq!(things(&program, CREATE_PATH), ["Game", "Menu", "Level", "Character", "Effect", "App", "Screen", "Icon", "Animation"]);
    let is_off = |program: &Program<AppState>| page_in(program, CREATE_PATH).runtime.disabled(&page_in(program, CREATE_PATH).page, CREATE.start);
    assert!(is_off(&program), "there is nothing to start");

    press_thing(&mut program, CREATE_PATH, "Level");
    assert_eq!(words(&program, CREATE_PATH), "Make a level: a cave with three lakes, for 2 minutes of play");
    assert!(!is_off(&program) && place.sessions().is_empty(), "nothing started yet");
    // The example is selected: what is typed takes its place, and stays at the
    // next press.
    type_words(&mut program, "a swamp");
    assert_eq!(words(&program, CREATE_PATH), "Make a level: a swamp");
    press_thing(&mut program, CREATE_PATH, "Icon");
    assert_eq!(words(&program, CREATE_PATH), "Make an icon: a swamp");

    press_node(&mut program, CREATE_PATH, CREATE.start.node());
    let [session] = place.sessions().try_into().expect("one session");
    let chat: String = chat_path(&session);
    assert_eq!((page(&program).open_files(), page(&program).temporary_files()), (["a.txt".to_string(), chat.clone(), "b.txt".to_string()].as_slice(), ["b.txt".to_string()].as_slice()));
    until(&mut program, |_| place.programs.chat(0).messages() == ["Make an icon: a swamp"]);
    assert!(content(&program).is_pane_shown(pane_of(&program, &chat)));
    assert!(matches!(picked_row(&program), Some(RowKey::Session(_))), "{:?}", picked_row(&program));
    type_words(&mut program, "and");
    assert_eq!(page_in(&program, &chat).text_of(chat_page::NAMES.prompt), Some("and"), "the chat has the keyboard");

    // The next one begins anew.
    tap(&mut program, &RowKey::Create);
    frames(&mut program);
    assert_eq!(words(&program, CREATE_PATH), "");
    // Enter starts too, and Shift+Enter is a new line.
    type_words(&mut program, "one");
    program.key(Key::Enter, Mods { shift: true, ..Mods::NONE });
    type_words(&mut program, "two");
    program.key(Key::Enter, Mods::NONE);
    frames(&mut program);
    until(&mut program, |_| place.programs.chat(1).messages() == ["one\ntwo"]);
    assert!(!page(&program).open_files().iter().any(|path| path == CREATE_PATH));
}

/// Without Claude Code the tab stays and says so, with the words in it. They are
/// there again after its tab was closed, and at the next start.
///
/// Red when a person loses what they typed.
#[test]
fn words_typed_in_create_are_not_lost() {
    let mut place: Place = Place::new("create_words", &["a.txt"]);
    place.programs = Arc::new(StandIn::default());
    let mut program: Program<AppState> = place.start();
    tap(&mut program, &RowKey::Create);
    frames(&mut program);
    type_words(&mut program, "A pause menu");
    program.key(Key::Enter, Mods::NONE);
    frames(&mut program);
    let ui: &PageUi = page_in(&program, CREATE_PATH);
    assert_eq!((ui.text_of(CREATE.trouble), ui.layout().expect("laid out").rect(CREATE.trouble).h > Epx::ZERO), (Some("Claude Code is not installed."), true));
    assert_eq!((words(&program, CREATE_PATH).as_str(), place.sessions().len()), ("A pause menu", 0));
    assert!(program.with_child_page(shown_box(&program), |page: &mut ProjectPage, host| page.close_pane(host, CREATE_PATH)));
    frames(&mut program);
    assert!(page(&program).open_files().is_empty());
    tap(&mut program, &RowKey::Create);
    frames(&mut program);
    assert_eq!(words(&program, CREATE_PATH), "A pause menu");
    program.quitting();
    drop(program);

    let mut again: Program<AppState> = place.start();
    frames(&mut again);
    assert_eq!(page(&again).open_files(), [CREATE_PATH], "the tab is open as it was");
    assert_eq!(words(&again, CREATE_PATH), "A pause menu");
}

/// "+ Create" in a tree that lies in another project's page opens there, and the
/// chat takes its place there: a session of the tree's project.
///
/// Red when the chat opens behind another project's tab, or is of the project
/// the person looks at.
#[test]
fn create_of_a_guest_tree_starts_where_the_person_is() {
    let place: Place = Place::new("create_guest", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let mut program: Program<AppState> = place.start_and_look();
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    let (tree, create): (String, String) = (guest_path(&place.folder, TREE_PATH), guest_path(&place.folder, CREATE_PATH));
    tap_in_guest_tree(&mut program, &tree, &RowKey::Create);
    frames(&mut program);
    assert_eq!(page(&program).open_files(), [tree.clone(), create.clone()]);
    type_words(&mut program, "A pet");
    press_node(&mut program, &create, CREATE.start.node());
    let [session] = place.sessions().try_into().expect("one session of the tree's project");
    let chat: String = guest_path(&place.folder, &chat_path(&session));
    assert_eq!((page(&program).folder(), page(&program).open_files()), (rover.as_path(), [tree, chat.clone()].as_slice()));
    assert!(page(&program).temporary_files().is_empty(), "the next file does not take the chat's place");
    until(&mut program, |_| place.programs.chat(0).messages() == ["A pet"]);
    type_words(&mut program, "ok");
    assert_eq!(page_in(&program, &chat).text_of(chat_page::NAMES.prompt), Some("ok"));
}

/// The tab as it opens, and with a thing picked in a narrow pane, for a look by
/// eye: `target/pictures/create*.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn create_is_drawn() {
    let place: Place = Place::new("create_drawn", &["a.txt"]);
    let mut program: Program<AppState> = place.start_and_look();
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let pictures: &Path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    tap(&mut program, &RowKey::Create);
    frames(&mut program);
    let draw = |program: &mut Program<AppState>, name: &str| gpu.draw_program(program).expect("the window is drawn").save_png(&pictures.join(name)).expect("the picture is saved");
    draw(&mut program, "create.png");
    press_thing(&mut program, CREATE_PATH, "Level");
    draw(&mut program, "create_level.png");
}
