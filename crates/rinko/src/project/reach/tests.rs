//! After any edit, the player has the code that a new start of the same source
//! would give it.
//!
//! Needed because an edit makes only that again which it is known to reach. A
//! way to reach something that nobody thought of leaves old code behind, and
//! old code that reads a field where it was before the edit does anything.

mod edits;
mod gone;
mod many_crates;
mod mistaken;
mod other_meaning;
#[path = "../../../tests/random/mod.rs"]
mod random;

use std::collections::BTreeMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rinko_player::message::{self, Data, Function};
use rustc_hash::FxHashMap;
use vfs::FileId;

use super::super::files;
use super::super::load::Loaded;
use super::super::made::{Made, Piece, digest_of_data, digest_of_function};
use super::super::redo::Redo;
use super::super::sources::db_text;
use super::super::{MistakeKind, Options, Project, Update, Values};
use super::{CratesOfFiles, with_users};
use crate::world::CrateSet;
use edits::{Dice, Edit};

const PROGRAM: &str = include_str!("tests/program.rs");
const CIRCLES: &str = include_str!("tests/circles.rs");
const TABLES: &str = include_str!("tests/tables.rs");

/// How many random edits are made to each program. `RINKO_EDITS=1000`: so many,
/// `RINKO_SEED=7`: others.
const EDITS: u32 = 50;

/// What is made of every function and piece of data, by name.
type Code = BTreeMap<String, u64>;

fn code_of(functions: &[Function], data: &[Data]) -> Code {
    // A constant is both: its value, and the function that works it out.
    let functions = functions.iter().map(|one| (format!("function {}", one.name), digest_of_function(one, &message::Target::hash)));
    functions.chain(data.iter().map(|one| (format!("data {}", one.name), digest_of_data(one)))).collect()
}

/// A project that is edited, and what a player would have by now.
struct Edited {
    project: Project,
    texts: Vec<(PathBuf, String)>,
    player: Code,
}

impl Edited {
    fn open(folder: &Path) -> Edited {
        let project = Project::open(&Options::of_test(folder), None, &|_| {}).unwrap();
        let mut edited = Edited { texts: source_of(&project), project, player: Code::new() };
        let first: Update = edited.set(&[]);
        assert!(first.mistakes.is_empty(), "{:#?}", first.mistakes);
        edited
    }

    fn set(&mut self, texts: &[(PathBuf, String)]) -> Update {
        let files: Vec<(PathBuf, Option<String>)> = texts.iter().map(|(path, text)| (path.clone(), Some(text.clone()))).collect();
        self.set_files(&files)
    }

    /// `None`: the file is gone.
    fn set_files(&mut self, files: &[(PathBuf, Option<String>)]) -> Update {
        for (path, text) in files {
            self.project.sources.take_edit(path.clone(), text.clone());
            let known: Option<usize> = self.texts.iter().position(|(known, _)| known == path);
            match (known, text.clone()) {
                (Some(at), Some(text)) => self.texts[at].1 = text,
                (Some(at), None) => _ = self.texts.remove(at),
                (None, Some(text)) => self.texts.push((path.clone(), text)),
                (None, None) => {}
            }
        }
        let mut update: Update = self.project.update();
        if matches!(update.values, Values::Lost { .. }) {
            self.player.clear();
            update.change = Some(self.project.everything());
        }
        if let Some(change) = &update.change {
            self.player.extend(code_of(&change.functions, &change.data));
        }
        update
    }

    /// What a new start would make of the source as it is.
    fn code_of_new_start(&self) -> Code {
        let mut made = Made::default();
        let round = self.project.sources.round(&made, &self.project.roots(), &Redo::everything(), &FxHashMap::default(), true);
        assert!(round.failed.is_empty(), "{:?}", round.failed.iter().map(|one| (&one.name, one.why.to_string())).collect::<Vec<_>>());
        made.keep(round);
        let (functions, data) = made.everything();
        code_of(&functions, &data)
    }

    fn compare(&self, after: &str) {
        let (functions, data) = self.project.made.everything();
        let (known, wants): (Code, Code) = (code_of(&functions, &data), self.code_of_new_start());
        let wrong = wants.iter().filter(|(name, digest)| self.player.get(*name) != Some(*digest)).map(|(name, _)| format!("{}: {name}", if self.player.contains_key(name) { "old" } else { "missing" }));
        let left_over = known.keys().filter(|name| !wants.contains_key(*name)).map(|name| format!("not needed: {name}"));
        let wrong: Vec<String> = wrong.chain(left_over).collect();
        if !wrong.is_empty() {
            let is_same: bool = (0..5).all(|_| self.code_of_new_start() == wants);
            panic!("after {after}{}: {wrong:#?}", if is_same { "" } else { " (new starts differ too)" });
        }
        self.check_crates();
    }

    /// An edit of what a piece is made of has to do with a crate that the piece has to
    /// do with. Else the edit would pass over it.
    fn check_crates(&self) {
        let Loaded { db, live, .. } = &self.project.sources.loaded;
        let crates_of_files = CratesOfFiles::new(db, live);
        let mut known: FxHashMap<FileId, CrateSet> = FxHashMap::default();
        for (_, Piece { origin, function, .. }) in self.project.made.all() {
            for read in &origin.reads {
                let file: FileId = read.place().file_id.original_file_respecting_includes(db).file_id(db);
                let edited: CrateSet = *known.entry(file).or_insert_with(|| with_users(db, live, crates_of_files.of(file)));
                let path: &Path = &self.project.sources.loaded.files.get(file).path;
                // Of a compiled crate, which nobody edits.
                if edited.is_empty() {
                    continue;
                }
                assert!(edited.has_one_of(origin.crates), "`{}`, of {:?}, is made of {read:?} in `{}`, which reaches {edited:?}", function.name, origin.crates, path.display());
            }
        }
    }

    /// Edits the project at random. Every other edit that compiles stays.
    fn edit_at_random(&mut self, count: u32, seed: u32) {
        let mut dice = Dice::new(seed);
        let mut found: BTreeMap<&str, Tally> = BTreeMap::new();
        for number in 1..=count {
            let Some(Edit { kind, what, new }) = edits::pick(&self.texts, number, &mut dice) else { continue };
            let before = |path: &PathBuf| self.texts.iter().find(|(known, _)| known == path).map(|(_, text)| text.clone());
            let old: Vec<(PathBuf, Option<String>)> = new.iter().map(|(path, _)| (path.clone(), before(path))).collect();
            let place: String = format!("edit {number} of seed {seed}, {what}");
            println!("{place}");
            let update: Update = self.set_files(&new);
            let tally: &mut Tally = found.entry(kind).or_default();
            if !update.mistakes.is_empty() {
                tally.mistakes += 1;
                let fixed: Update = self.set_files(&old);
                assert!(fixed.mistakes.is_empty(), "{place}, taken back: {:#?}", fixed.mistakes);
                self.compare(&format!("{place}, which was a mistake and was taken back"));
                continue;
            }
            tally.edits += 1;
            tally.pieces += update.made_count;
            tally.took += update.took;
            self.compare(&place);
            if dice.below(2) == 0 {
                self.set_files(&old);
                self.compare(&format!("{place}, taken back"));
            }
        }
        for (kind, Tally { edits, mistakes, pieces, took }) in found {
            println!("{kind}: {edits} compiled, {mistakes} did not, {} pieces and {:?} on average", pieces / edits.max(1) as usize, took / edits.max(1));
        }
    }
}

/// Of one kind of edit.
#[derive(Default)]
struct Tally {
    /// Those that compiled.
    edits: u32,
    mistakes: u32,
    /// How many were made for them, and how long that took.
    pieces: usize,
    took: Duration,
}

/// The files of the project's own source, each with its text.
fn source_of(project: &Project) -> Vec<(PathBuf, String)> {
    let files = project.sources.loaded.files.live().filter(|(_, path)| path.extension().is_some_and(|it| it == "rs"));
    files.map(|(id, path)| (path.to_path_buf(), db_text(&project.sources.loaded.db, id).to_string())).collect()
}

fn from_env(name: &str, or: u32) -> u32 {
    std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(or)
}

/// A project with this program.
fn folder_with(name: &str, program: &str) -> PathBuf {
    let folder: PathBuf = std::env::temp_dir().join(format!("rinko-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).unwrap();
    // As a project's files are named: on a Mac the folder for temporary ones is
    // behind a link.
    let folder: PathBuf = files::followed(&folder).unwrap();
    std::fs::write(folder.join("Cargo.toml"), format!("[workspace]\n[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")).unwrap();
    std::fs::write(folder.join("src/main.rs"), program).unwrap();
    std::fs::write(folder.join("src/tables.rs"), TABLES).unwrap();
    folder
}

#[test]
fn edits_at_random_give_the_code_of_a_new_start() {
    let folder: PathBuf = folder_with("reach", PROGRAM);
    Edited::open(&folder).edit_at_random(from_env("RINKO_EDITS", EDITS), from_env("RINKO_SEED", 1));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when a type reaches what has to do with another one of the same name.
#[test]
fn a_type_reaches_only_what_has_to_do_with_it() {
    let folder: PathBuf = folder_with("reach-type", PROGRAM);
    let mut edited = Edited::open(&folder);
    let (path, text): (PathBuf, String) = edited.texts[0].clone();
    let other: String = text.replace("        pub deep: u64,\n        pub thin: u8,\n", "        pub thin: u8,\n        pub deep: u64,\n");
    assert_ne!(other, text);
    let update: Update = edited.set(&[(path, other)]);
    assert!(update.mistakes.is_empty() && update.made_count == 1, "{} made, {:#?}", update.made_count, update.mistakes);
    edited.compare("another order of fields");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when an edit of a function's body reaches all that names another one whose
/// code was copied into it: with `opaque`, that is the whole of a large program.
#[test]
fn an_edited_body_reaches_nobody_who_names_what_it_calls() {
    let program: &str = "const fn opaque(color: u32) -> u32 {\n    color << 8 | 255\n}\n\nstruct Page<const COLOR: u32>;\n\nimpl<const COLOR: u32> Page<COLOR> {\n    fn color(&self) -> u32 {\n        std::hint::black_box(COLOR)\n    }\n}\n\nconst RED: Page<{ opaque(0xff0000) }> = Page;\n\n#[inline(never)]\nfn picked(at: u32) -> u32 {\n    opaque(at)\n}\n\nfn main() {\n    println!(\"{} {}\", RED.color(), picked(3));\n}\n";
    let folder: PathBuf = folder_with("reach-body", program);
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts[0].0.clone();
    let update: Update = edited.set(&[(path, program.replace("opaque(at)", "opaque(at + 1)"))]);
    assert_eq!((update.made_count, update.mistakes.len()), (1, 0));
    edited.compare("the body changed");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when all code is made again because a macro in a module of tests names the
/// static: nobody knows what a macro makes of a name.
#[test]
fn a_static_reaches_no_module_of_tests() {
    let program: &str = "#[cfg(test)]\nmod checks;\n\nstatic PAGE: u32 = 3;\n\nfn main() {\n    println!(\"{}\", std::hint::black_box(&PAGE));\n}\n";
    let folder: PathBuf = folder_with("reach-static", program);
    std::fs::write(folder.join("src/checks.rs"), "macro_rules! page {\n    () => {\n        super::PAGE\n    };\n}\n\n#[test]\nfn is_three() {\n    assert_eq!(page!(), 3);\n}\n").unwrap();
    let mut edited = Edited::open(&folder);
    let path: PathBuf = folder.join("src/main.rs");
    let update: Update = edited.set(&[(path, program.replace("= 3", "= 5"))]);
    assert_eq!((update.made_count, update.mistakes.len()), (1, 0));
    edited.compare("another page");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when all code of a program is made again for a test that somebody writes while
/// it runs.
#[test]
fn an_edit_of_tests_makes_no_code() {
    let program: &str = "#[cfg(test)]\nmod checks;\n\nfn main() {\n    println!(\"{}\", std::hint::black_box(3));\n}\n\n#[cfg(test)]\nmod tests {\n    struct Row(u32);\n}\n";
    let checks: &str = "macro_rules! three {\n    () => {\n        3\n    };\n}\n\n#[test]\nfn is_three() {\n    assert_eq!(three!(), 3);\n}\n";
    let folder: PathBuf = folder_with("reach-edit-of-tests", program);
    let (main, file): (PathBuf, PathBuf) = (folder.join("src/main.rs"), folder.join("src/checks.rs"));
    std::fs::write(&file, checks).unwrap();
    let mut edited = Edited::open(&folder);
    let in_main: String = program.replace("struct Row(u32);", "struct Row(u32);\n    impl Drop for Row {\n        fn drop(&mut self) {}\n    }\n    macro_rules! four { () => { 4 }; }");
    for (path, text) in [(&file, Some(checks.replace("        3\n", "        2 + 1\n"))), (&main, Some(in_main)), (&file, None)] {
        let update: Update = edited.set_files(&[(path.clone(), text)]);
        assert_eq!((update.made_count, update.mistakes.len()), (0, 0), "{}", path.display());
        edited.compare("an edit of tests");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when all code is made again for a file that was empty for a moment, as many
/// programs leave it before they write it.
#[test]
fn a_file_that_was_empty_reaches_what_it_did_before() {
    let (count, calls): (String, String) = forty_functions();
    let main: String = format!("mod about;\nmod parts;\n\npub struct Rows(pub u32);\n\n{count}\nfn told(page: &mut impl parts::Page<Rows>) -> u32 {{\n    page.show(&mut Rows(9))\n}}\n\nfn main() {{\n    println!(\"{{}}\", {calls}told(&mut about::About::default()));\n}}\n");
    let parts: &str = "pub trait Page<T> {\n    const WIDE: &'static u32;\n    type Handler;\n    fn show(&mut self, of: &mut T) -> u32;\n}\n\npub static WIDTH: u32 = 7;\n\npub enum Handler {\n    Back,\n}\n";
    let about: &str = "use crate::Rows;\nuse crate::parts::*;\n\n#[derive(Default)]\npub struct About;\n\nimpl Page<Rows> for About {\n    const WIDE: &'static u32 = &WIDTH;\n    type Handler = Handler;\n\n    fn show(&mut self, of: &mut Rows) -> u32 {\n        of.0 + *Self::WIDE\n    }\n}\n";
    let folder: PathBuf = folder_with("reach-was-empty", &main);
    let file: PathBuf = folder.join("src/about.rs");
    std::fs::write(&file, about).unwrap();
    std::fs::write(folder.join("src/parts.rs"), parts).unwrap();
    let mut edited = Edited::open(&folder);
    assert!(edited.set(&[(file.clone(), String::new())]).is_held);
    let update: Update = edited.set(&[(file, about.replace("of.0 +", "of.0 -"))]);
    assert!(update.mistakes.is_empty() && (1..12).contains(&update.made_count), "{update:#?}");
    edited.compare("a file that was empty");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when a type that is new or gone in one module has code made again that means
/// something else by its name.
#[test]
fn a_type_that_comes_or_goes_reaches_no_other_with_its_name() {
    let (count, calls): (String, String) = forty_functions();
    let main: String = format!("mod lists;\nmod sizes;\nmod words;\n\nuse lists::*;\n\nstruct Shown(lists::Row);\n\n{count}\nfn main() {{\n    println!(\"{{}}\", {calls}wide(Shown(Row(3)).0) + sizes::wide() + words::Shape::ALL.len() as u32);\n}}\n");
    let lists: &str = "pub struct Row(pub u32);\n\n#[inline(never)]\npub fn wide(row: Row) -> u32 {\n    row.0\n}\n";
    let words: &str = "macro_rules! words {\n    ($name:ident: $($one:ident),+) => {\n        pub enum $name {\n            $($one),+\n        }\n\n        impl $name {\n            pub const ALL: &'static [$name] = &[$($name::$one),+];\n        }\n    };\n}\n\nwords!(Shape: Row, Page);\n";
    let sizes: &str = "#[inline(never)]\npub fn wide() -> u32 {\n    std::hint::black_box(4)\n}\n";
    let folder: PathBuf = folder_with("reach-other-with-its-name", &main);
    for (name, text) in [("lists", lists), ("words", words), ("sizes", sizes)] {
        std::fs::write(folder.join(format!("src/{name}.rs")), text).unwrap();
    }
    let mut edited = Edited::open(&folder);
    let with_row: String = format!("{sizes}\n#[allow(dead_code)]\npub struct Row(u8);\n");
    let with_use: String = with_row.replace("black_box(4)", "black_box(Row(4).0 as u32)");
    for (text, made) in [(with_row.as_str(), 0..1), (sizes, 0..2), (&with_use, 1..3), (&with_row, 1..3), (sizes, 0..2)] {
        let update: Update = edited.set(&[(folder.join("src/sizes.rs"), text.to_string())]);
        assert!(update.mistakes.is_empty() && made.contains(&update.made_count), "{made:?}: {update:#?}");
        edited.compare(text);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when code stays that has something by a path through a `pub use …::*`, and now gets
/// something else there.
#[test]
fn what_moved_to_another_module_is_found_by_a_path() {
    let main: &str = "mod first;\nmod second;\nmod shown;\n\npub use first::*;\npub use second::*;\n\nfn main() {\n    println!(\"{} {} {} {}\", shown::by_path(), shown::by_use(), shown::of_row(&shown::row()), second());\n}\n";
    let shown: &str = "use crate::Wide;\n\npub fn by_path() -> usize {\n    size_of::<crate::Wide>()\n}\n\npub fn by_use() -> usize {\n    size_of::<Wide>()\n}\n\npub fn row() -> crate::Row {\n    crate::Row(3)\n}\n\npub fn of_row(row: &crate::Row) -> u32 {\n    row.0 as u32\n}\n";
    let (first, second): (&str, &str) = ("pub type Wide = u32;\npub struct Row(pub u32);\n", "pub fn second() -> u32 {\n    2\n}\n");
    let folder: PathBuf = folder_with("reach-moved-by-path", main);
    let path = |name: &str| folder.join(format!("src/{name}.rs"));
    for (name, text) in [("first", first), ("second", second), ("shown", shown)] {
        std::fs::write(path(name), text).unwrap();
    }
    let moved: String = format!("{second}{}", first.replace("u32", "u64"));
    let mut edited = Edited::open(&folder);
    for in_one in [true, false] {
        for (of_first, of_second) in [("", moved.as_str()), (first, second)] {
            let files: [(PathBuf, String); 2] = [(path("first"), of_first.to_string()), (path("second"), of_second.to_string())];
            let update: Update = if in_one { edited.set(&files) } else { files.map(|file| edited.set(&[file])).into_iter().last().unwrap() };
            assert!(update.mistakes.is_empty(), "{:#?}", update.mistakes);
            edited.compare("what moved");
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when all code is made again because a file that takes in all names of another one
/// has the name of a new type, or because tests name what was edited.
#[test]
fn a_new_type_with_a_name_that_others_have_reaches_who_takes_it() {
    let program: &str = "mod rows;\nmod sizes;\n\nuse sizes::*;\n\nstruct Shown(Option<u32>, rows::Row);\n\n#[cfg(test)]\nfn wide() -> u32 {\n    WIDE\n}\n\nfn shown() -> usize {\n    size_of::<Shown>() + WIDE\n}\n\nfn main() {\n    println!(\"{}\", shown());\n}\n\n#[cfg(test)]\nmod tests {\n    macro_rules! wide {\n        () => {\n            super::WIDE\n        };\n    }\n}\n";
    let sizes: &str = "pub const WIDE: usize = 3;\n";
    let folder: PathBuf = folder_with("reach-common-name", program);
    std::fs::write(folder.join("src/rows.rs"), "pub struct Row(pub u64);\n").unwrap();
    std::fs::write(folder.join("src/sizes.rs"), sizes).unwrap();
    let mut edited = Edited::open(&folder);
    let mut made_after = |file: &str, text: String| {
        let update: Update = edited.set(&[(folder.join(file), text)]);
        assert!(update.mistakes.is_empty(), "{:#?}", update.mistakes);
        edited.compare(file);
        update.made_count
    };
    assert_eq!(made_after("src/sizes.rs", format!("{sizes}struct Row(u8);\n")), 0);
    let of_main: [usize; 2] = [made_after("src/sizes.rs", sizes.replace('3', "4")), made_after("src/main.rs", program.replace("+ WIDE", "- WIDE"))];
    assert!(of_main.iter().all(|made| (1..4).contains(made)), "{of_main:?}");
    // Here it takes the name from the standard library's.
    assert!(made_after("src/sizes.rs", format!("{sizes}pub struct Option<T>(pub T);\n")) > 0);
    assert!(made_after("src/sizes.rs", sizes.to_string()) > 0);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when a caller stays as it is though a new start copies something else into
/// it: a function that is short now, that may take long now, or that calls back.
#[test]
fn callers_follow_what_can_be_copied() {
    let program: &str = "fn one(x: u32) -> u32 {\n    x + 1\n}\nfn up(x: u32) -> u32 {\n    one(x) * 3\n}\nfn down(x: u32) -> u32 {\n    if x == 0 { 1 } else { up(x - 1) + 2 }\n}\nfn main() {\n    println!(\"{} {}\", down(std::env::args().count() as u32), up(4));\n}\n";
    let long: String = (1..30).map(|n| format!("    if y % 7 == {n} {{\n        y ^= x / {n};\n    }}\n")).collect();
    let edits: [(&str, &str, &str); 3] = [
        ("a long function", "    x + 1\n", &format!("    let mut y = x;\n{long}    y\n")),
        ("one that prints", "    x + 1\n", "    println!(\"{x}\");\n    x + 1\n"),
        ("a circle", "    one(x) * 3\n", "    if x > 5 { down(x - 2) } else { one(x) }\n"),
    ];
    let folder: PathBuf = folder_with("reach-callers", program);
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts[0].0.clone();
    for (what, old, new) in edits {
        assert!(program.contains(old));
        for text in [program.replace(old, new), program.to_string()] {
            let update: Update = edited.set(&[(path.clone(), text)]);
            assert!(update.mistakes.is_empty(), "{what}: {:#?}", update.mistakes);
            edited.compare(what);
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when functions that call each other are made again because an edited one
/// calls them now. Then all that the edit reaches is made twice.
#[test]
fn a_new_call_leaves_a_circle_as_it_is() {
    let program: &str = "#[inline(never)]\nfn is_even(x: u32) -> bool {\n    x == 0 || is_odd(x - 1)\n}\n#[inline(never)]\nfn is_odd(x: u32) -> bool {\n    x != 0 && is_even(x - 1)\n}\n#[inline(never)]\nfn is_small(x: u32) -> bool {\n    x < 7\n}\nfn main() {\n    println!(\"{} {}\", is_even(4), is_small(3));\n}\n";
    let folder: PathBuf = folder_with("reach-circle", program);
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts[0].0.clone();
    let update: Update = edited.set(&[(path, program.replace("x < 7", "x < 7 && is_odd(x)"))]);
    assert_eq!((update.made_count, update.mistakes.len()), (1, 0));
    edited.compare("a call of a circle");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when a function with too much code to copy more into it is made again for
/// each edit of one that it calls, or stays as it is when that one got so short that a
/// new start copies it.
#[test]
fn a_long_caller_is_made_again_only_for_a_shorter_function() {
    let program = |lines: usize| {
        let short: String = (0..lines).map(|n| format!("    x = x.rotate_left(3) ^ {n};\n")).collect();
        let long: String = (0..2000).map(|n| format!("    x = x.rotate_left(5) ^ {n};\n")).collect();
        format!("fn short(mut x: u32) -> u32 {{\n{short}    x\n}}\n#[inline(never)]\nfn long(mut x: u32) -> u32 {{\n{long}    short(x)\n}}\nfn main() {{\n    println!(\"{{}}\", long(std::env::args().count() as u32));\n}}\n")
    };
    let folder: PathBuf = folder_with("reach-long", &program(8));
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts[0].0.clone();
    for (lines, made) in [(9, 1), (1, 1), (9, 2)] {
        let update: Update = edited.set(&[(path.clone(), program(lines))]);
        assert_eq!((update.made_count, update.mistakes.len()), (made, 0), "{lines} lines");
        edited.compare(&format!("{lines} lines"));
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Whatever thread comes first to one of the functions that call each other.
#[test]
fn a_new_start_gives_the_same_code_each_time() {
    let folder: PathBuf = folder_with("reach-circles", CIRCLES);
    let mut edited = Edited::open(&folder);
    let first: Code = edited.code_of_new_start();
    for _ in 0..from_env("RINKO_STARTS", 20) {
        let other: Code = edited.code_of_new_start();
        let changed: Vec<&String> = first.keys().chain(other.keys()).filter(|name| first.get(*name) != other.get(*name)).collect();
        assert!(changed.is_empty(), "{changed:#?}");
    }
    edited.edit_at_random(from_env("RINKO_EDITS", EDITS), from_env("RINKO_SEED", 1));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The same with programs that nobody wrote.
#[test]
fn edits_of_random_programs_give_the_code_of_a_new_start() {
    let folder: PathBuf = folder_with("reach-random", "fn main() {}\n");
    let mut edited = Edited::open(&folder);
    let first: u32 = from_env("RINKO_SEED", 1);
    for seed in first..first + from_env("RINKO_RANDOM", 2) {
        let program: (PathBuf, String) = (edited.texts[0].0.clone(), random::random_program(seed));
        let update: Update = edited.set(&[program]);
        assert!(update.mistakes.is_empty(), "{:#?}", update.mistakes);
        edited.compare(&format!("program {seed} came in"));
        edited.edit_at_random(from_env("RINKO_EDITS", EDITS), seed);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when rust-analyzer panics in its search for the mistake.
#[test]
fn a_type_that_is_not_known_is_a_mistake() {
    let program = |ty: &str| format!("fn main() {{\n    let all = Vec{ty}::new();\n    println!(\"{{}}\", all.first().map_or(0, |one| one.len()));\n}}\n");
    let folder: PathBuf = folder_with("reach-unknown", &program("::<String>"));
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts[0].0.clone();
    let update: Update = edited.set(&[(path.clone(), program(""))]);
    assert!(update.mistakes.iter().any(|one| one.line == 3 && one.text.starts_with("type annotations needed")), "{:#?}", update.mistakes);
    assert!(edited.set(&[(path, program("::<&str>"))]).mistakes.is_empty());
    edited.compare("the type is known again");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// rust-analyzer finds nothing wrong with it, and no code calls `double` by its
/// name.
#[test]
fn a_function_that_no_longer_fits_its_use_is_a_mistake() {
    let folder: PathBuf = folder_with("reach-use", PROGRAM);
    let mut edited = Edited::open(&folder);
    let (path, text): (PathBuf, String) = edited.texts[0].clone();
    let update: Update = edited.set(&[(path.clone(), text.replace("fn double(x: u32)", "fn double(x: u32, _: &str)"))]);
    assert!(update.is_held && update.mistakes.iter().any(|one| one.text.contains("`double` is used as a function with other parameters")), "{update:#?}");
    assert!(edited.set(&[(path, text)]).mistakes.is_empty());
    edited.compare("the parameter is gone again");

    // One that is refused stays as it was, and is gone in the next text.
    let (path, text): (PathBuf, String) = edited.texts[0].clone();
    let refused: Update = edited.set(&[(path.clone(), text.replace("    x * 2\n", "    _ = async || x;\n    x * 2\n"))]);
    assert!(refused.mistakes.iter().any(|one| one.kind == MistakeKind::Limit), "{refused:#?}");
    assert!(edited.set(&[(path, "fn main() { println!(\"other\"); }\n".to_string())]).mistakes.is_empty());
    edited.compare("another program came");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when code for a type stays that went and came back as another one, while a
/// mistake kept the program as it was.
#[test]
fn what_came_back_as_something_else_is_made_again() {
    let program: &str = "mod rows;\n\nstatic START: u32 = 3;\n\nfn all() -> usize {\n    let mut rows = Vec::new();\n    rows.push(rows::first());\n    rows.extend(rows::first().next());\n    std::hint::black_box(&rows).len() + std::mem::size_of_val(&rows[0]) + START as usize\n}\n\nfn main() {\n    println!(\"{}\", all());\n}\n";
    let rows = |fields: &str, values: &str| format!("#[derive(Clone)]\npub struct Row {{ {fields} }}\nimpl Row {{\n    pub fn next(&self) -> Option<Row> {{\n        Some(self.clone())\n    }}\n}}\npub fn first() -> Row {{\n    Row {{ {values} }}\n}}\n");
    let folder: PathBuf = folder_with("reach-back", program);
    std::fs::write(folder.join("src/rows.rs"), rows("a: u8", "a: 1")).unwrap();
    let mut edited = Edited::open(&folder);
    let file = |name: &str, text: Option<String>| (folder.join("src").join(name), text);
    let other: String = rows("a: u8, b: String", "a: 1, b: String::new()");
    let held: [(PathBuf, Option<String>); 3] = [
        file("rows.rs", None),
        file("rows.rs", Some("pub fn first() -> u32 {\n    Row\n}\n".to_string())),
        file("main.rs", Some(program.replace("static START: u32 = 3;", ""))),
    ];
    for (number, mistake) in held.into_iter().enumerate() {
        let update: Update = edited.set_files(&[mistake]);
        assert!(update.is_held, "{number}: {:#?}", update.mistakes);
        let text: String = if number % 2 == 0 { other.clone() } else { rows("a: u8", "a: 1") };
        let fixed: Update = edited.set_files(&[file("rows.rs", Some(text)), file("main.rs", Some(program.replace("= 3", &format!("= {}", number + 4))))]);
        assert!(fixed.mistakes.is_empty(), "{number}: {:#?}", fixed.mistakes);
        edited.compare(&format!("mistake {number} is fixed"));
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Functions that no edit has to do with, and the start of a sum with a call of
/// each.
fn forty_functions() -> (String, String) {
    let one = |number: u32| (format!("#[inline(never)]\nfn other_{number}(x: u32) -> u32 {{\n    std::hint::black_box(x) + {number}\n}}\n"), format!("other_{number}(1) + "));
    (0..40).map(one).unzip()
}

/// Red when another function in a trait has all made again, or when code calls
/// what was at a place in the trait's table before.
#[test]
fn another_function_in_a_trait_gives_the_code_of_a_new_start() {
    let (count, calls): (String, String) = forty_functions();
    let program: String = format!(
        "{count}
trait Named {{
    // first

    fn name(&self) -> String;
}}
trait Shape: std::fmt::Debug + Named {{
    fn area(&self) -> u32;
    // more

    fn twice(&self) -> u32 {{
        self.area() * 2
    }}
}}
#[derive(Debug)]
struct Row(u32);
impl Named for Row {{ fn name(&self) -> String {{ \"row\".to_string() }} }}
impl Shape for Row {{ fn area(&self) -> u32 {{ self.0 }} }}
#[inline(never)]
fn through(shape: &dyn Shape) -> u32 {{ shape.twice() + shape.area() }}
#[inline(never)]
fn named(of: &dyn Named) -> String {{ of.name() }}
fn plain(shape: &impl Shape) -> u32 {{ shape.twice() }}
fn main() {{
    let row = std::hint::black_box(Row(3));
    println!(\"{{}} {{row:?}} {{}}\", named(&row as &dyn Shape), {calls}through(&row) + plain(&row));
}}
"
    );
    let folder: PathBuf = folder_with("reach-trait", &program);
    let mut edited = Edited::open(&folder);
    let edits: [(&str, &str); 7] = [
        ("// first", "fn first(&self) -> u32 { 1 }"),
        ("// more", "fn more(&self, by: u32) -> u32 { by + 1 }"),
        ("shape.twice() + ", "shape.twice() + shape.more(2) + "),
        ("area(", "area_by(3, "),
        ("fn area_by(3, &self", "fn area_by(&self, by: u32"),
        ("fn first(&self) -> u32 { 1 }", "// first"),
        ("-> u32 { self.0 }", "-> u32 { self.0 + by } fn twice(&self) -> u32 { 7 }"),
    ];
    for (old, new) in edits {
        let (path, text): (PathBuf, String) = edited.texts.iter().find(|(path, _)| path.ends_with("main.rs")).unwrap().clone();
        let update: Update = edited.set(&[(path, text.replace(old, new))]);
        // Between two of them the program does not compile.
        if new != "area_by(3, " {
            assert!(update.mistakes.is_empty(), "{new}: {:#?}", update.mistakes);
            edited.compare(new);
        }
        assert!(update.made_count < 40, "{new}: {} made", update.made_count);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when code goes on with a type that a `use` does not bring any more, or
/// when another one has all made again.
#[test]
fn a_type_from_another_module_gives_the_code_of_a_new_start() {
    let (count, calls): (String, String) = forty_functions();
    // In a file of their own: where a type of `a` is gone, all bodies are made
    // again of a file that had it from there.
    let (others, calls): (String, String) = (count.replace("fn other_", "pub fn other_"), calls.replace("other_", "others::other_"));
    let program: String = format!(
        "mod a;
mod b;
mod others;
mod c {{
    pub fn made() -> super::Row {{ Default::default() }}
}}
use a::Row;
struct Page {{ row: Row, wide: u32 }}
fn wide_of(page: &Page) -> u32 {{ page.wide }}
fn sum_of(row: &Row) -> u32 {{ row.sum() }}
trait Room {{
    fn room(&self) -> u32;
    fn twice(&self) -> u32 {{ self.room() * 2 }}
}}
impl Room for Row {{ fn room(&self) -> u32 {{ self.sum() + size_of::<Row>() as u32 }} }}
impl Row {{ fn more(&self) -> u32 {{ self.sum() + 3 }} }}
#[inline(never)]
fn room_of(of: &dyn Room) -> u32 {{ of.twice() }}
fn main() {{
    let page = std::hint::black_box(Page {{ row: c::made(), wide: 3 }});
    println!(\"{{}} {{:?}}\", {calls}wide_of(&page) + sum_of(&page.row) + room_of(&page.row) + page.row.more(), page.row);
}}
"
    );
    let first: &str = "#[derive(Debug, Default)]\npub struct Row {\n    pub one: u8,\n}\n\nimpl Row {\n    pub fn sum(&self) -> u32 {\n        u32::from(self.one)\n    }\n}\n";
    let second: &str = "#[derive(Debug, Default)]\npub struct Row {\n    pub two: u64,\n    pub one: u32,\n}\n\nimpl Row {\n    pub fn sum(&self) -> u32 {\n        self.one + 1\n    }\n}\n";
    let folder: PathBuf = folder_with("reach-moved", &program);
    std::fs::write(folder.join("src/others.rs"), others).unwrap();
    std::fs::write(folder.join("src/a.rs"), first).unwrap();
    std::fs::write(folder.join("src/b.rs"), second).unwrap();
    let mut edited = Edited::open(&folder);
    let from_b: String = program.replace("use a::Row", "use b::Row");
    let edits: [(&str, [(&str, &str); 3]); 3] = [
        ("another", [("main.rs", &from_b), ("a.rs", first), ("b.rs", second)]),
        ("the first again", [("main.rs", &program), ("a.rs", first), ("b.rs", second)]),
        ("one that moved", [("main.rs", &from_b), ("a.rs", ""), ("b.rs", first)]),
    ];
    for (what, files) in edits {
        let path = |name: &str| edited.texts.iter().find(|(path, _)| path.ends_with(name)).unwrap().0.clone();
        let files: Vec<(PathBuf, String)> = files.iter().map(|(name, text)| (path(name), text.to_string())).collect();
        let update: Update = edited.set(&files);
        assert!(update.mistakes.is_empty(), "{what}: {:#?}", update.mistakes);
        assert!(update.made_count < 40, "{what}: {} made", update.made_count);
        edited.compare(what);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when code calls what a type had by a `#[derive]` and has no more, or when
/// one more has all made again.
#[test]
fn another_derive_gives_the_code_of_a_new_start() {
    let program = |derives: &str, more: &str, body: &str| {
        let (count, calls): (String, String) = forty_functions();
        // What is below an edit has another line in it for a new start.
        format!("{count}\nfn rows() -> Vec<Row> {{\n    vec![Row {{ a: 1 }}, Row {{ a: 2 }}]\n}}\n\nfn main() {{\n    let rows = rows();\n    let row = &rows[0];\n    {body}\n    println!(\"{{}}\", {calls}rows.len() as u32 + row.a);\n}}\n\n#[derive({derives})]\nstruct Row {{\n    a: u32,\n}}\n{more}")
    };
    let folder: PathBuf = folder_with("reach-derive", &program("Clone", "", "std::hint::black_box(rows.clone());"));
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts[0].0.clone();
    let by_hand: &str = "impl std::fmt::Debug for Row {\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {\n        f.write_str(\"row\")\n    }\n}\n";
    let (copied, shown, compared) = ("std::hint::black_box(rows.clone());", "println!(\"{rows:?} {:?}\", Some(&row));", "std::hint::black_box((rows.clone() == rows, std::rc::Rc::new(*row) == std::rc::Rc::new(*row)));");
    let edits: [(&str, &str, &str); 7] = [
        ("Clone, Debug", "", copied),
        ("Clone, Copy, Debug", "", copied),
        ("Clone, Copy, Debug", "", shown),
        ("PartialEq, Clone, Copy, Debug", "", compared),
        ("PartialEq, Eq, Clone, Copy, Debug", "", compared),
        ("Clone, Debug", "", shown),
        ("Clone", by_hand, shown),
    ];
    for (derives, more, body) in edits {
        let update: Update = edited.set(&[(path.clone(), program(derives, more, body))]);
        assert!(update.mistakes.is_empty(), "{derives}: {:#?}", update.mistakes);
        assert!(update.made_count < 40, "{derives}: {} made", update.made_count);
        edited.compare(derives);
    }
    // Something that is gone and is still needed is a mistake, until it is back:
    // where the code that needs it was edited too, and where it was not.
    for shown in ["println!(\"{row:?}\");", "println!(\"{:?}\", *row);"] {
        for _ in 0..2 {
            let update: Update = edited.set(&[(path.clone(), program("Clone", "", shown))]);
            assert!(update.mistakes.iter().any(|one| one.text == "`Row` doesn't implement `Debug`"), "{shown}: {:#?}", update.mistakes);
            let fixed: Update = edited.set(&[(path.clone(), program("Clone, Debug", "", shown))]);
            assert!(fixed.mistakes.is_empty(), "{shown}: {:#?}", fixed.mistakes);
            edited.compare(shown);
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when the program takes in an `==` that can't be made because the type of a
/// field has none, or when that `==` is called for good, where a new start copies it
/// in.
#[test]
fn a_derive_that_needs_another_one_waits_for_it() {
    let program = |of_pair: &str, of_kind: &str, body: &str| {
        let types: String = format!("#[derive({of_pair})]\nstruct Pair {{\n    a: u32,\n}}\n\n#[derive({of_kind})]\nenum Kind {{\n    One(u32),\n    Two(Pair),\n}}\n");
        format!("{types}\nfn told(kinds: &[Kind; 2]) -> String {{\n    {body}\n}}\n\nfn main() {{\n    let kinds = std::hint::black_box([Kind::One(1), Kind::Two(Pair {{ a: 1 }})]);\n    println!(\"{{}}\", told(&kinds));\n}}\n")
    };
    let (shown, compared) = ("format!(\"{kinds:?}\")", "format!(\"{}\", kinds[0] == kinds[1])");
    let folder: PathBuf = folder_with("reach-derive-back", &program("Debug", "Debug", shown));
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts[0].0.clone();
    let mut set = |of_pair: &str, of_kind: &str, body: &str| {
        let update: Update = edited.set(&[(path.clone(), program(of_pair, of_kind, body))]);
        if update.mistakes.is_empty() {
            edited.compare(&format!("{of_pair}, {of_kind}"));
        }
        update
    };
    assert!(!set("Debug", "Debug, PartialEq", compared).mistakes.is_empty());
    let both: &str = "Debug, PartialEq";
    assert!(set(both, both, compared).mistakes.is_empty());
    for (fewer, body) in [("Debug", compared), ("PartialEq", shown)] {
        assert!(set(both, both, body).mistakes.is_empty());
        let without: Update = set(fewer, both, body);
        assert!(without.is_held && !without.mistakes.is_empty(), "{fewer}: {:#?}", without.mistakes);
        assert!(set(both, both, body).mistakes.is_empty());
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when a function that a macro wrote for a type keeps the fields that the type
/// had, or when an edit of such a type has all made again.
#[test]
fn what_a_derive_wrote_follows_its_type() {
    let program = |before: &str, fields: &str, more: &str| {
        let others: String = (0..40).map(|number| format!("#[inline(never)]\nfn other_{number}(x: u32) -> u32 {{\n    std::hint::black_box(x) + {number}\n}}\n")).collect();
        let calls: String = (0..40).map(|number| format!("other_{number}(1) + ")).collect();
        format!("use names::Names;\n\npub trait Named {{\n    fn place(name: &str) -> usize;\n    fn twice(name: &str) -> usize {{\n        Self::place(name) * 2\n    }}\n}}\n\npub trait Find {{\n    type Found;\n    fn find(&self, name: &str) -> Self::Found;\n}}\n\n#[inline(never)]\npub fn found<F: Find>(by: F, name: &str) -> F::Found {{\n    by.find(name)\n}}\n\n{others}\nfn main() {{\n    let name = std::env::args().next().unwrap();\n    println!(\"{{}}\", {calls}1 + (Row::place(&name) + Row::twice(&name)) as u32);\n}}\n\n{before}\nstruct Row {{\n    {fields}\n}}\n{more}")
    };
    let folder: PathBuf = folder_with("reach-names", &program("#[derive(Names)]", "a: u32,", ""));
    std::fs::create_dir_all(folder.join("names/src")).unwrap();
    std::fs::write(folder.join("names/Cargo.toml"), "[package]\nname = \"names\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lib]\nproc-macro = true\n").unwrap();
    std::fs::write(folder.join("names/src/lib.rs"), include_str!("tests/names.rs")).unwrap();
    std::fs::write(folder.join("Cargo.toml"), std::fs::read_to_string(folder.join("Cargo.toml")).unwrap() + "[dependencies]\nnames = { path = \"names\" }\n").unwrap();
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts.iter().find(|(path, _)| path.ends_with("src/main.rs")).unwrap().0.clone();
    let by_hand: &str = "impl Named for Row {\n    fn place(name: &str) -> usize {\n        name.len()\n    }\n}\n";
    let edits: [(&str, &str, &str); 8] = [
        ("#[derive(Names)]", "a: u32, b: u32,", ""),
        ("#[derive(Names)]", "c: String, b: u32,", ""),
        ("#[derive(Debug, Names)]", "c: String, b: u32,", ""),
        ("#[derive(Debug, Names)]\n#[names(some)]", "c: String,", ""),
        ("#[derive(Debug, Names)]\n#[names(others)]", "c: String,", "#[derive(Names)]\n#[names(some)]\nstruct Another {\n    d: u8,\n}\n"),
        ("#[derive(Debug, Names)]\n#[names(others)]", "c: String,", "#[derive(Names)]\n#[names(some)]\nstruct Another {\n    d: u8, e: u8\n}\n"),
        ("#[derive(Debug, Names)]\n#[names(others)]", "c: String,", ""),
        ("", "a: u32,", by_hand),
    ];
    for (number, (before, fields, more)) in edits.into_iter().enumerate() {
        let update: Update = edited.set(&[(path.clone(), program(before, fields, more))]);
        assert!(update.mistakes.is_empty(), "edit {number}: {:#?}", update.mistakes);
        println!("edit {number}: {} made", update.made_count);
        edited.compare(&format!("edit {number}"));
        // A word more or less before the type, or none at all, can make it anything.
        assert!(update.made_count < 40 || matches!(number, 3 | 6 | 7), "edit {number}: {} made", update.made_count);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when Rinko asks for the text of a file that has none yet.
#[test]
fn a_new_file_comes_with_the_source_that_names_it() {
    let folder: PathBuf = folder_with("reach-new", PROGRAM);
    let mut edited = Edited::open(&folder);
    for (file, text) in [("words.txt", "salt"), ("words.rs", "pub const FIRST: &str = include_str!(\"words.txt\");\n")] {
        edited.project.set_text(&folder.join("src").join(file), text.to_string());
    }
    let (path, text): (PathBuf, String) = edited.texts[0].clone();
    let uses: String = text.replace("fn main() {\n", "mod words;\n\nfn main() {\n    println!(\"{}\", words::FIRST);\n");
    assert_ne!(uses, text);
    let update: Update = edited.set(&[(path.clone(), uses)]);
    assert!(update.mistakes.is_empty() && update.made_count < 10, "{} made, {:#?}", update.made_count, update.mistakes);
    edited.compare("the files came");

    // Whoever writes a module saves its file first.
    let new: (PathBuf, String) = (folder.join("src/score.rs"), "pub fn best() -> u32 { 7 }\n".to_string());
    let update: Update = edited.set(&[new]);
    assert!(update.mistakes.is_empty() && update.made_count == 0, "{} made, {:#?}", update.made_count, update.mistakes);
    let update: Update = edited.set(&[(path.clone(), text.replace("fn main() {\n", "mod score;\n\nfn main() {\n    println!(\"{}\", score::best());\n"))]);
    assert!(update.mistakes.is_empty() && update.made_count < 10, "{} made, {:#?}", update.made_count, update.mistakes);
    edited.compare("another module came, and the first one went");
    let update: Update = edited.set_files(&[(path, Some(text)), (folder.join("src/score.rs"), None)]);
    assert!(update.mistakes.is_empty() && update.made_count < 10, "{} made, {:#?}", update.made_count, update.mistakes);
    edited.compare("no module is left");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when code keeps the bytes that a file had, or when more is made again
/// than what is made of them.
#[test]
fn a_file_with_other_bytes_gives_the_code_of_a_new_start() {
    let program: &str = "include!(\"pages.rs\");\nconst ONE: &[u8] = include_bytes!(\"one.bin\");\nconst LENGTH: usize = include_bytes!(\"one.bin\").len();\nstatic WHOLE: [u8; LENGTH] = *include_bytes!(\"one.bin\");\nfn icon() -> &'static [u8] {\n    include_bytes!(\"icon.bin\")\n}\nfn first() -> usize {\n    ONE.len()\n}\nfn main() {\n    println!(\"{} {} {} {} {}\", icon()[0], first(), WHOLE.len(), BUILD.images.len(), IMAGES.len());\n}\n";
    let pages: &str = "pub struct Build { pub images: &'static [(&'static str, &'static [u8])] }\npub static IMAGES: &[(&str, &[u8])] = &[(\"star\", include_bytes!(\"star.bin\"))];\npub static BUILD: Build = Build { images: IMAGES };\n";
    let folder: PathBuf = folder_with("reach-bytes", program);
    std::fs::write(folder.join("src/pages.rs"), pages).unwrap();
    let write = |name: &str, bytes: &[u8]| std::fs::write(folder.join("src").join(name), bytes).unwrap();
    ["one.bin", "icon.bin", "star.bin"].iter().for_each(|name| write(name, b"a"));
    let mut edited = Edited::open(&folder);
    for (name, bytes) in [("one.bin", b"bb".as_slice()), ("icon.bin", b"c"), ("star.bin", b"dd"), ("star.bin", b"e")] {
        write(name, bytes);
        edited.project.file_changed(&folder.join("src").join(name)).unwrap();
        assert!(edited.project.has_edits(), "{name}");
        let update: Update = edited.set(&[]);
        assert!(update.mistakes.is_empty() && update.change.is_some() && update.made_count <= 2, "{name}: {} made, {:?}", update.made_count, update.mistakes);
        edited.compare(name);
        assert!(!edited.project.has_edits(), "{name}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when that is in another order at each start: then the code is not that of the last
/// start, and all crates are read for it.
#[test]
fn what_runs_before_main_is_in_one_order() {
    let section: &str = match () {
        () if cfg!(windows) => ".CRT$XCU",
        () if cfg!(target_os = "macos") => "__DATA,__mod_init_func",
        () => ".init_array",
    };
    let module = |name: &str| format!("mod {name} {{\n    extern \"C\" fn run() {{}}\n    #[used]\n    #[unsafe(link_section = {section:?})]\n    static RUN: extern \"C\" fn() = run;\n}}\n");
    let program: String = ["f", "b", "e", "a", "d", "c"].map(module).concat() + "fn main() {}\n";
    let folder: PathBuf = folder_with("reach-before-main", &program);
    let update: Update = Project::open(&Options::of_test(&folder), None, &|_| {}).unwrap().update();
    let change = update.change.unwrap();
    let before = change.functions.iter().find(|one| one.name.as_str().starts_with("before main")).unwrap();
    let called: Vec<&str> = before.links.iter().filter_map(|link| if let message::Target::Data(name) = &link.to { name.as_str().rsplit("::").nth(1) } else { None }).collect();
    assert_eq!(called, ["a", "b", "c", "d", "e", "f"]);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when the text of such a file is empty, when `../words/.txt` is missing, or when
/// code keeps the text that a file had.
#[test]
fn a_macro_puts_the_name_of_a_file_together() {
    let program: &str = "macro_rules! words {\n    ($name:literal) => {\n        include_str!(concat!(\"../words/\", $name, \".txt\"))\n    };\n}\nmacro_rules! bytes {\n    ($name:ident) => {\n        include_bytes!(concat!(\"../words/\", stringify!($name), \".bin\"))\n    };\n}\nconst MOON: &str = words!(\"moon\");\nfn sun() -> &'static str {\n    words!(\"sun\")\n}\nfn star() -> &'static [u8] {\n    bytes!(star)\n}\nfn main() {\n    println!(\"{MOON} {} {:?}\", sun(), star());\n}\n";
    let folder: PathBuf = folder_with("reach-put-together", program);
    std::fs::create_dir_all(folder.join("words")).unwrap();
    let write = |name: &str, bytes: &[u8]| std::fs::write(folder.join("words").join(name), bytes).unwrap();
    ["moon.txt", "sun.txt", "star.bin"].iter().for_each(|name| write(name, name.as_bytes()));
    let mut edited = Edited::open(&folder);
    let has_text = |update: &Update, text: &[u8]| update.change.iter().flat_map(|change| &change.data).any(|data| data.bytes.windows(text.len()).any(|bytes| bytes == text));
    for (name, bytes) in [("moon.txt", b"round".as_slice()), ("sun.txt", b"warm"), ("star.bin", b"\xff\xfe"), ("star.bin", b"\xfd\xfe"), ("sun.txt", b"hot")] {
        write(name, bytes);
        edited.project.file_changed(&folder.join("words").join(name)).unwrap();
        assert!(edited.project.has_edits(), "{name}");
        let update: Update = edited.set(&[]);
        assert!(update.mistakes.is_empty() && has_text(&update, bytes), "{name}: {:?}", update.mistakes);
        edited.compare(name);
    }
    std::fs::remove_file(folder.join("words/moon.txt")).unwrap();
    let update: Update = Project::open(&Options::of_test(&folder), None, &|_| {}).unwrap().update();
    let [mistake] = &update.mistakes[..] else { panic!("{:#?}", update.mistakes) };
    assert!(mistake.line == 11 && mistake.text.starts_with("there is no file `") && mistake.text.ends_with("moon.txt`"), "{mistake:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// `RINKO_TEST_PROJECT`: its folder. No file of it is written.
#[test]
#[ignore = "takes a project of your own"]
fn edits_at_random_of_a_project() {
    let folder: PathBuf = std::env::var("RINKO_TEST_PROJECT").unwrap().into();
    Edited::open(&folder).edit_at_random(from_env("RINKO_EDITS", EDITS), from_env("RINKO_SEED", 1));
}
