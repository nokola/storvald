//! A project whose program uses crates that are live too, as Storvald does with a
//! change in gogo-ui.

use std::path::PathBuf;

use super::{Edited, Update, folder_with, from_env};

const MAIN: &str = include_str!("many/main.rs");
const ENGINE: &str = include_str!("many/engine.rs");
const WORDS: &str = include_str!("many/words.rs");

/// The program uses `engine` and `words`, and `engine` uses `words`.
fn folder_with_crates(name: &str) -> PathBuf {
    let folder: PathBuf = folder_with(name, MAIN);
    std::fs::remove_file(folder.join("src/tables.rs")).unwrap();
    let write = |file: &str, text: &str| {
        std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
        std::fs::write(folder.join(file), text).unwrap();
    };
    let package = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\n{more}");
    write("words/Cargo.toml", &package("words", ""));
    write("words/src/lib.rs", WORDS);
    write("words/src/words.txt", "none of them");
    write("engine/Cargo.toml", &package("engine", "words = { path = \"../words\" }\n"));
    write("engine/src/lib.rs", ENGINE);
    let own: String = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap();
    write("Cargo.toml", &format!("{own}[dependencies]\nengine = {{ path = \"engine\" }}\nwords = {{ path = \"words\" }}\n"));
    folder
}

#[test]
fn edits_at_random_of_many_crates_give_the_code_of_a_new_start() {
    let folder: PathBuf = folder_with_crates("reach-many");
    Edited::open(&folder).edit_at_random(from_env("RINKO_EDITS", 100), from_env("RINKO_SEED", 1));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when all of the program is made again because `Mutex::new` in a static has the
/// name of the function that was edited.
#[test]
fn one_of_many_functions_with_a_name_reaches_what_calls_it() {
    let folder: PathBuf = folder_with_crates("reach-one-new");
    let mut edited = Edited::open(&folder);
    let (value, field) = ("Marked(Place { x, y: x as i64 })", "struct Marked(Place);");
    assert!(MAIN.contains(value) && MAIN.contains(field));
    let edits = [MAIN.replace(value, "Marked(Place { x, y: 0 })"), MAIN.replace(value, "Marked(Place { x, y: 0 }, x)").replace(field, "struct Marked(Place, i32);")];
    for text in edits {
        let update: Update = edited.set(&[(folder.join("src/main.rs"), text)]);
        assert!(update.mistakes.is_empty(), "{:#?}", update.mistakes);
        assert!((1..10).contains(&update.made_count), "{} pieces", update.made_count);
        edited.compare("another `Marked::new`");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when all code of `engine` and `words` is made again for an edit in the program,
/// or all of `words` for one in `engine`: neither can name what was edited.
#[test]
fn an_edit_that_can_be_anything_leaves_the_crates_that_cannot_name_it() {
    let folder: PathBuf = folder_with_crates("reach-anything");
    let mut edited = Edited::open(&folder);
    let all: usize = edited.project.made.all().filter(|(_, piece)| !piece.origin.is_settled()).count();
    let mut made_after = |file: &str, text: &str, old: &str, new: &str| {
        assert_eq!(text.matches(old).count(), 1, "{old}");
        let (path, text): (PathBuf, String) = (folder.join(file), text.replace(old, new));
        let update: Update = edited.set(&[(path, text)]);
        assert!(update.mistakes.is_empty(), "{new}: {:#?}", update.mistakes);
        edited.compare(new);
        update.made_count
    };
    let (program, engine, words) = ("src/main.rs", "engine/src/lib.rs", "words/src/lib.rs");
    let of_program: [usize; 2] = [("WIDTH: u32 = 7", "WIDTH: u32 = 9"), ("First, Second", "First, Second, Third")].map(|(old, new)| made_after(program, MAIN, old, new));
    let of_engine: usize = made_after(engine, ENGINE, "x: 1, y: 2", "x: 1, y: 3");
    let of_words: usize = made_after(words, WORDS, "Left, Right", "Left, Right, Middle");
    assert!(of_program.iter().all(|made| *made < of_engine) && of_engine < of_words, "{all} pieces, {of_program:?} for the program, {of_engine} for engine, {of_words} for words");
    std::fs::remove_dir_all(&folder).unwrap();
}
