//! What happens to a project's files beside edits: they are made, renamed and
//! deleted, `Cargo.toml` changes, and so do things that are no code.

use rinko::project::Project;

use super::*;

const MAIN: &str = r#"
mod sea;
mod words;

fn main() {
    let mut at: u32 = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn say(at: u32) {
    println!("at = {at} {} {}", sea::name(), words::first());
}
"#;

/// A project whose files are on disk, and only there.
pub struct Saved {
    pub live: Live,
}

impl Saved {
    /// `files`: more than `src/main.rs`.
    pub fn start(name: &str, main: &str, files: &[(&str, &str)]) -> Saved {
        Saved::start_with(name, main, "", files)
    }

    /// `dependencies`: lines for its `Cargo.toml`.
    pub fn start_with(name: &str, main: &str, dependencies: &str, files: &[(&str, &str)]) -> Saved {
        let folder: PathBuf = folder_of(name);
        for part in ["src", "tests", "examples", "units", "data", "build.rs"] {
            _ = std::fs::remove_dir_all(folder.join(part));
            _ = std::fs::remove_file(folder.join(part));
        }
        write_all(&folder, files);
        Saved { live: Live::start_with(name, main, dependencies) }
    }

    pub fn save(&self, path: &str, text: &str) {
        write(&self.live.folder.join(path), text);
    }

    pub fn replace(&self, path: &str, old: &str, new: &str) {
        let text: String = std::fs::read_to_string(self.live.folder.join(path)).unwrap();
        assert_eq!(text.matches(old).count(), 1, "`{old}` in {path}");
        self.save(path, &text.replace(old, new));
    }

    pub fn rename(&self, from: &str, to: &str) {
        std::fs::create_dir_all(self.live.folder.join(to).parent().unwrap()).unwrap();
        std::fs::rename(self.live.folder.join(from), self.live.folder.join(to)).unwrap();
    }

    /// The first mistakes that come, and there are some.
    pub fn mistakes(&self) -> Vec<rinko::project::Mistake> {
        match self.live.until(TIME_TO_ASK, |news| matches!(news, News::Mistakes { mistakes, .. } if !mistakes.is_empty())) {
            News::Mistakes { mistakes, .. } => mistakes,
            _ => unreachable!(),
        }
    }

    pub fn until_mended(&self) {
        self.live.until(TIME_TO_ASK, |news| matches!(news, News::Mistakes { mistakes, .. } if mistakes.is_empty()));
    }

    /// Waits for these words in what the program prints. It must not have
    /// started again before.
    pub fn until_shown(&self, words: &str) -> u32 {
        let is_it = |news: &News| match news {
            News::StartsAgain { .. } | News::Failed(_) | News::Panicked(_) | News::Ended { .. } => panic!("{news:?}"),
            News::Printed { line, .. } => line.contains(words),
            _ => false,
        };
        match self.live.until(TIME_TO_ASK, is_it) {
            News::Printed { line, .. } => number_in(&line),
            _ => unreachable!(),
        }
    }
}

/// Cargo runs, and rustc builds a small crate, after those that build for the
/// other tests: one at a time, in the folder that all projects share.
pub const TIME_TO_ASK: Duration = Duration::from_secs(300);

#[test]
fn files_are_made_renamed_and_deleted_while_the_program_runs() {
    let sea: &str = "pub fn name() -> &'static str {\n    \"sea\"\n}\n";
    let words: &str = "pub fn first() -> &'static str {\n    include_str!(\"../data/words.txt\").trim()\n}\n";
    let project = Saved::start("live-files", MAIN, &[("src/sea.rs", sea), ("src/words.rs", words), ("data/words.txt", "salt\n"), ("tests/all.rs", "#[test]\nfn all() {}\n"), ("examples/one.rs", "fn main() {}\n")]);
    let first: u32 = project.until_shown("sea salt");

    // Files that are no part of the program.
    project.save("tests/all.rs", "#[test]\nfn all() {\n    assert!(true);\n}\n");
    project.save("examples/one.rs", "fn main() {\n    println!();\n}\n");
    project.save("examples/two.rs", "fn main() {}\n");
    project.save("data/words.txt", "foam\n");
    project.until_shown("sea foam");

    // A module becomes a folder, and the folder gets another name.
    project.rename("src/sea.rs", "src/sea/mod.rs");
    project.replace("src/sea/mod.rs", "\"sea\"", "\"lake\"");
    project.until_shown("lake foam");
    project.save("src/sea/deep.rs", "pub const NAME: &str = \"pond\";\n");
    project.replace("src/sea/mod.rs", "    \"lake\"", "    deep::NAME");
    project.replace("src/sea/mod.rs", "pub fn name", "mod deep;\n\npub fn name");
    project.until_shown("pond foam");
    project.rename("src/sea", "src/water");
    let mistakes = project.mistakes();
    assert!(mistakes.iter().any(|one| one.file.ends_with("src/main.rs") && one.line == 2 && one.text == "this module has no file `sea.rs` or `sea/mod.rs`"), "{mistakes:?}");
    project.save("src/main.rs", &MAIN.replace("mod sea;", "mod water;").replace("sea::name", "water::name"));
    project.until_mended();
    project.replace("src/water/deep.rs", "\"pond\"", "\"rain\"");
    project.until_shown("rain foam");

    // A file that source names before it is there.
    project.replace("src/words.rs", "words.txt", "more.txt");
    let mistakes = project.mistakes();
    assert!(mistakes[0].file.ends_with("src/words.rs") && mistakes[0].line == 2 && mistakes[0].text.starts_with("there is no file") && mistakes[0].text.contains("more.txt"), "{mistakes:?}");
    project.save("data/more.txt", "wind\n");
    project.until_shown("rain wind");
    project.save("data/more.txt", "fog\n");
    assert!(project.until_shown("rain fog") > first);
}

#[test]
fn a_file_with_a_mistake_says_so_once_and_in_words() {
    let project = Saved::start("live-mistake", "mod sea;\n\nfn main() {\n    loop {\n        println!(\"at = 1 {}\", sea::name());\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n", &[("src/sea.rs", "pub fn name() -> u32 {\n    1\n}\n")]);
    project.until_shown("at = 1 1");
    project.save("src/sea.rs", "pub fn name() -> u32 {\n    let two = ;\n    2\n}\n");
    let mistakes = project.mistakes();
    assert_eq!(mistakes.iter().map(|one| (one.line, one.column, one.text.as_str(), one.function.is_some())).collect::<Vec<_>>(), [(2, 15, "expected expression", true)], "{mistakes:?}");
    project.save("src/sea.rs", "pub fn name() -> u32 {\n    2\n}\n");
    project.until_mended();
    // A new module with one.
    project.save("src/new.rs", "pub fn other( {}\n");
    project.save("src/sea.rs", "#[path = \"new.rs\"]\nmod new;\n\npub fn name() -> u32 {\n    3\n}\n");
    let mistakes = project.mistakes();
    assert!(mistakes[0].file.ends_with("src/new.rs"), "{mistakes:?}");
    project.save("src/new.rs", "pub fn other() {}\n");
    project.until_shown("at = 1 3");
}

/// As a page's pictures: a build script writes them, and a list that it writes
/// too names them. The list stays the same when a picture has another color.
#[test]
fn bytes_that_source_takes_in_are_as_new_as_their_file() {
    const MAIN: &str = r#"
include!(concat!(env!("OUT_DIR"), "/pictures.rs"));

static LOGO: &[u8] = include_bytes!("../data/logo.bin");

fn icon() -> &'static [u8] {
    include_bytes!("../data/icon.bin")
}

fn main() {
    loop {
        println!("at = 1 {:?} {LOGO:?} {:?}", PICTURES[0].1, icon());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;
    const SCRIPT: &str = r##"
fn main() {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=data/color.txt");
    let color: u8 = std::fs::read_to_string("data/color.txt").unwrap().trim().parse().unwrap();
    std::fs::write(out.join("star.bin"), [255, color]).unwrap();
    let list = r#"pub static PICTURES: &[(&str, &[u8])] = &[("star", include_bytes!(concat!(env!("OUT_DIR"), "/star.bin")))];"#;
    std::fs::write(out.join("pictures.rs"), list).unwrap();
}
"##;
    // Not a character of any text.
    let save_bytes = |project: &Saved, path: &str, bytes: &[u8]| std::fs::write(project.live.folder.join(path), bytes).unwrap();
    let project = Saved::start("live-bytes", MAIN, &[("build.rs", SCRIPT), ("data/color.txt", "1\n"), ("data/logo.bin", "L"), ("data/icon.bin", "I")]);
    project.until_shown("[255, 1] [76] [73]");
    project.save("data/color.txt", "2\n");
    project.until_shown("[255, 2] [76] [73]");
    save_bytes(&project, "data/logo.bin", &[254, 3]);
    project.until_shown("[255, 2] [254, 3] [73]");
    save_bytes(&project, "data/icon.bin", &[253, 4]);
    project.until_shown("[255, 2] [254, 3] [253, 4]");

    // Files that are not there yet, one named by a static, one in a function.
    for (named, line, bytes, shown) in [("logo", 4, [252, 5], "[255, 2] [252, 5] [253, 4]"), ("icon", 7, [251, 6], "[255, 2] [252, 5] [251, 6]")] {
        project.replace("src/main.rs", &format!("{named}.bin"), &format!("new_{named}.bin"));
        let mistakes = project.mistakes();
        assert_eq!(mistakes.iter().map(|one| (one.line, one.text.starts_with("there is no file") && one.text.contains(named))).collect::<Vec<_>>(), [(line, true)], "{mistakes:?}");
        save_bytes(&project, &format!("data/new_{named}.bin"), &bytes);
        project.until_shown(shown);
    }
}

/// After `Cargo.toml` changed: cargo has answered and the build scripts have run,
/// and the project has not taken that in yet.
#[test]
fn a_file_saved_before_new_crates_are_taken_in_counts() {
    const MAIN: &str = "include!(concat!(env!(\"OUT_DIR\"), \"/word.rs\"));\n\nfn main() {\n    println!(\"{WORD}\");\n}\n";
    const SCRIPT: &str = r#"
fn main() {
    println!("cargo:rerun-if-changed=data/word.txt");
    let word: String = std::fs::read_to_string("data/word.txt").unwrap();
    let file = std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("word.rs");
    std::fs::write(file, format!("const WORD: &str = {word:?};\n")).unwrap();
}
"#;
    const NAME: &str = "live-saved-before";
    let folder: PathBuf = folder_of(NAME);
    write_all(&folder, &[("Cargo.toml", &manifest(NAME, "")), ("src/main.rs", MAIN), ("build.rs", SCRIPT), ("data/word.txt", "one")]);
    let open = || {
        let mut project: Project = Project::open(&options_of(&folder), Some(env!("CARGO_BIN_EXE_rinko").as_ref()), &|_| {}).unwrap();
        assert!(project.update().mistakes.is_empty());
        project
    };
    let mut project: Project = open();
    let cargo_toml: PathBuf = folder.join("Cargo.toml");
    write(&cargo_toml, &(manifest(NAME, "") + "\n[features]\nmore = []\n"));
    project.file_changed(&cargo_toml).unwrap();
    assert!(project.has_other_crates());
    let answer = project.question(Some(env!("CARGO_BIN_EXE_rinko").as_ref())).ask(&|_| {});
    write(&folder.join("data/word.txt"), "two");
    project.take_crates(answer).unwrap();
    assert!(project.update().mistakes.is_empty());
    assert!(project.is_same_as(&open().start().unwrap()).unwrap());
}

/// Red when a save is lost in a project that a person opens by a link to its
/// folder: cargo, rustc and the system each have their own way to name a file
/// there.
#[test]
fn a_project_behind_a_link_takes_in_every_save() {
    const MAIN: &str = r#"
mod word;

static LOGO: &[u8] = include_bytes!("../data/logo.bin");

fn show() {
    println!("at = 1 {} {LOGO:?}", word::said());
}

fn main() {
    loop {
        show();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;
    let says = |word: &str| format!("pub fn said() -> &'static str {{\n    \"{word}\"\n}}\n");
    let folder: PathBuf = linked_folder("live-linked");
    let project = Saved::start("live-linked", MAIN, &[("src/word.rs", &says("one")), ("data/logo.bin", "L")]);
    project.until_shown("one [76]");
    project.save("src/word.rs", &says("two"));
    project.until_shown("two [76]");
    project.save("data/logo.bin", "M");
    project.until_shown("two [77]");
    project.save("src/more.rs", &says("three"));
    project.save("src/main.rs", &MAIN.replace("mod word;", "mod more;").replace("word::said", "more::said"));
    project.until_shown("three [77]");
    // Another program may save it by the folder's own name.
    write(&folder.join("src/more.rs"), &says("four"));
    project.until_shown("four [77]");
}
