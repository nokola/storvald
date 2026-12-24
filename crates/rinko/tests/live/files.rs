//! What happens to a project's files beside edits: they are made, renamed and
//! deleted, `Cargo.toml` changes, and so do things that are no code.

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
        let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        for part in ["src", "tests", "examples", "units", "data", "build.rs"] {
            _ = std::fs::remove_dir_all(folder.join(part));
            _ = std::fs::remove_file(folder.join(part));
        }
        for (path, text) in files {
            write(&folder, path, text);
        }
        Saved { live: Live::start_with(name, main, dependencies) }
    }

    pub fn save(&self, path: &str, text: &str) {
        write(&self.live.folder, path, text);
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
            News::StartsAgain { .. } | News::Failed(_) | News::Ended { .. } => panic!("{news:?}"),
            News::Printed { line, .. } => line.contains(words),
            _ => false,
        };
        match self.live.until(TIME_TO_ASK, is_it) {
            News::Printed { line, .. } => number_in(&line),
            _ => unreachable!(),
        }
    }
}

/// Cargo runs, and rustc builds a small crate.
const TIME_TO_ASK: Duration = Duration::from_secs(60);

fn write(folder: &Path, path: &str, text: &str) {
    let file: PathBuf = folder.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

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
