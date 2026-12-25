//! What a project lacks at its next start: files were deleted while no Rinko
//! ran. The program from last time is there first and has their content: all of
//! these have a window. It must not hear that they are gone before it has the code
//! that goes without them.

use super::files::Saved;
use super::*;

fn start(name: &str, main: &str, files: &[(&str, &str)]) -> Saved {
    Saved::start_with(name, main, &with_window(), files)
}

/// The project once more, after `change` in its folder: the program from last
/// time runs, and Rinko reads the project behind it.
fn start_again(project: Saved, dependencies: &str, change: impl FnOnce(&Path)) -> Saved {
    let folder: PathBuf = project.live.folder.clone();
    drop(project);
    change(&folder);
    let name: String = folder.file_name().unwrap().to_string_lossy().into_owned();
    let main: String = std::fs::read_to_string(folder.join("src/main.rs")).unwrap();
    let again = Saved { live: Live::begin(&name, &main, &(with_window() + dependencies)) };
    let first: News = again.live.until(TIME_TO_START, |_| true);
    assert!(matches!(first, News::Started { .. }), "{first:?}");
    again
}

/// The program starts again, because somebody changed its Rust meanwhile, and shows
/// these words.
fn until_new(project: &Saved, words: &str) {
    let news: News = project.live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. } | News::Failed(_) | News::Panicked(_) | News::Ended { .. }));
    assert!(matches!(&news, News::StartsAgain { why, .. } if why == "your code changed since the last run"), "{news:?}");
    project.until_shown(words);
}

fn replace(file: &Path, old: &str, new: &str) {
    let text: String = std::fs::read_to_string(file).unwrap();
    assert!(text.contains(old), "`{old}` in {}", file.display());
    std::fs::write(file, text.replace(old, new)).unwrap();
}

const TAKES_IN: &str = r#"
static LOGO: &[u8] = include_bytes!("../data/logo.bin");
const TONE: &[u8] = include_bytes!("../data/tone.bin");

fn icon() -> &'static [u8] {
    include_bytes!("../data/icon.bin")
}

fn words() -> &'static str {
    include_str!("../data/words.txt")
}

fn main() {
    let mut at: u32 = 0;
    loop {
        at = step(at);
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn step(at: u32) -> u32 {
    at + 1
}

fn say(at: u32) {
    println!("at = {at} {LOGO:?} {TONE:?} {:?} {}", icon(), words());
}
"#;

const TAKEN_IN: [(&str, &str); 4] = [("data/logo.bin", "A"), ("data/tone.bin", "B"), ("data/icon.bin", "C"), ("data/words.txt", "sea")];

#[test]
fn files_that_code_takes_in_have_another_name_at_the_next_start() {
    let project = start("live-gone-renamed", TAKES_IN, &TAKEN_IN);
    project.until_shown("[65] [66] [67] sea");
    let project = start_again(project, "", |folder| {
        for (file, text) in TAKEN_IN {
            std::fs::remove_file(folder.join(file)).unwrap();
            let new: String = file.replace("data/", "data/new_");
            std::fs::write(folder.join(&new), format!("{text}!")).unwrap();
            replace(&folder.join("src/main.rs"), file, &new);
        }
    });
    until_new(&project, "[65, 33] [66, 33] [67, 33] sea!");
}

/// It runs on as it was, and somebody tells what is missing.
#[test]
fn files_that_code_takes_in_are_gone_at_the_next_start() {
    let project = start("live-gone", TAKES_IN, &TAKEN_IN);
    project.until_shown("[65] [66] [67] sea");
    let project = start_again(project, "", |folder| TAKEN_IN.iter().for_each(|(file, _)| std::fs::remove_file(folder.join(file)).unwrap()));
    let mistakes = project.mistakes();
    let is_told = |(file, _): &(&str, &str)| mistakes.iter().any(|one| one.text.starts_with("there is no file") && one.text.replace('\\', "/").contains(file));
    assert!(TAKEN_IN.iter().all(is_told), "{mistakes:?}");
    let before: u32 = project.until_shown("[65] [66] [67] sea");
    // What has nothing to do with them shows.
    project.replace("src/main.rs", "at + 1", "at + 1000");
    while project.until_shown("[65] [66] [67] sea") < before + 1000 {}

    TAKEN_IN.iter().for_each(|(file, text)| project.save(file, &format!("{text}?")));
    project.until_shown("[65, 63] [66, 63] [67, 63] sea?");
}

/// Red when the old code reads the new file: each says which one it takes.
#[test]
fn old_code_never_has_the_new_content_of_a_file() {
    const MAIN: &str = r#"
static SHAPE: &[u8] = include_bytes!("../data/shape.bin");

fn main() {
    let mut at: u32 = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn say(at: u32) {
    let sides: &[u8; 1] = include_bytes!("../data/sides.bin");
    assert_eq!((SHAPE[0], sides[0]), (b'1', b'1'));
    println!("at = {at} shape {}", 1);
}
"#;
    let project = start("live-new-content", MAIN, &[("data/shape.bin", "1"), ("data/sides.bin", "1")]);
    project.until_shown("shape 1");
    let project = start_again(project, "", |folder| {
        write_all(folder, &[("data/shape.bin", "2"), ("data/sides.bin", "2")]);
        replace(&folder.join("src/main.rs"), "(b'1', b'1')", "(b'2', b'2')");
        replace(&folder.join("src/main.rs"), "{}\", 1)", "{}\", 2)");
    });
    until_new(&project, "shape 2");
}

#[test]
fn a_module_is_gone_at_the_next_start() {
    const MAIN: &str = r#"
mod sea;
mod sky;

fn main() {
    let mut at: u32 = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn say(at: u32) {
    println!("at = {at} {} {}", sea::name(), sky::name());
}
"#;
    let project = start("live-gone-module", MAIN, &[("src/sea.rs", "pub fn name() -> &'static str {\n    \"sea\"\n}\n"), ("src/sky.rs", "pub fn name() -> &'static str {\n    \"sky\"\n}\n")]);
    project.until_shown("sea sky");
    // One with the code that names it, and one that got another name.
    let project = start_again(project, "", |folder| {
        std::fs::remove_file(folder.join("src/sky.rs")).unwrap();
        std::fs::rename(folder.join("src/sea.rs"), folder.join("src/lake.rs")).unwrap();
        let main: &Path = &folder.join("src/main.rs");
        replace(main, "mod sky;\n", "");
        replace(main, "sky::name()", "\"no sky\"");
        replace(main, "sea", "lake");
    });
    until_new(&project, "sea no sky");

    // One that code still names.
    let project = start_again(project, "", |folder| std::fs::remove_file(folder.join("src/lake.rs")).unwrap());
    let mistakes = project.mistakes();
    assert!(mistakes.iter().any(|one| one.text.starts_with("this module has no file `lake.rs`")), "{mistakes:?}");
    project.until_shown("sea no sky");
    project.save("src/lake.rs", "pub fn name() -> &'static str {\n    \"pond\"\n}\n");
    until_new(&project, "pond no sky");
}

/// As TurboDot has the pages and pictures of an app: a build script lists what
/// is in a folder, and the program has the bytes in it.
#[test]
fn a_picture_that_a_build_script_lists_is_gone_at_the_next_start() {
    const MAIN: &str = r#"
include!(concat!(env!("OUT_DIR"), "/pictures.rs"));

fn main() {
    let mut at: u32 = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn say(at: u32) {
    println!("at = {at} {:?} {:?} {}", MOON, first(), PICTURES.len());
}
"#;
    const SCRIPT: &str = r##"
fn main() {
    println!("cargo:rerun-if-changed=pictures");
    let mut files: Vec<_> = std::fs::read_dir("pictures").unwrap().map(|file| file.unwrap().path().canonicalize().unwrap()).collect();
    files.sort();
    let names: String = files.iter().map(|file| {
        let name = file.file_stem().unwrap().to_str().unwrap().to_uppercase();
        format!("pub const {name}: &[u8] = include_bytes!(r\"{}\");\n", file.display())
    }).collect();
    let list: String = files.iter().map(|file| format!("include_bytes!(r\"{}\"), ", file.display())).collect();
    let first = files.first().map(|file| format!("include_bytes!(r\"{}\")", file.display())).unwrap();
    let source = format!("{names}pub static PICTURES: &[&[u8]] = &[{list}];\npub fn first() -> &'static [u8] {{\n    {first}\n}}\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("pictures.rs"), source).unwrap();
}
"##;
    _ = std::fs::remove_dir_all(folder_of("live-gone-picture/pictures"));
    let project = start("live-gone-picture", MAIN, &[("build.rs", SCRIPT), ("pictures/bear.bin", "B"), ("pictures/moon.bin", "M"), ("pictures/star.bin", "S")]);
    project.until_shown("[77] [66] 3");
    // One that only the list has, and one that the code names too.
    let project = start_again(project, "", |folder| {
        std::fs::remove_file(folder.join("pictures/bear.bin")).unwrap();
        std::fs::rename(folder.join("pictures/moon.bin"), folder.join("pictures/sun.bin")).unwrap();
        replace(&folder.join("src/main.rs"), "MOON", "SUN");
    });
    until_new(&project, "[77] [83] 2");

    // One that the code still names.
    let project = start_again(project, "", |folder| std::fs::remove_file(folder.join("pictures/sun.bin")).unwrap());
    let mistakes = project.mistakes();
    assert!(mistakes.iter().any(|one| one.file.ends_with("src/main.rs") && one.text.contains("SUN")), "{mistakes:?}");
    project.until_shown("[77] [83] 2");
}

/// Red when Rinko takes the source of the new crate for empty, because the program
/// from last time has no text of it: each call of it is a mistake then, until
/// somebody saves its file.
#[test]
fn a_crate_of_ones_own_comes_and_goes_between_two_starts() {
    const MAIN: &str = r#"
fn main() {
    let mut at: u32 = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn say(at: u32) {
    println!("at = {at} {}", "no unit");
}
"#;
    const UNITS: &str = "units = { path = \"units\" }\n";
    // It may have to start again: cargo has other crates.
    let until_shown = |project: &Saved, words: &str| {
        project.live.until(TIME_TO_START, |news| match news {
            News::Panicked(_) | News::Ended { .. } | News::Failed(_) => panic!("{news:?}"),
            News::Printed { line, .. } => line.contains(words),
            _ => false,
        });
    };
    let project = start("live-gone-crate", MAIN, &[]);
    until_shown(&project, "no unit");
    let project = start_again(project, UNITS, |folder| {
        write_all(&folder.join("units"), &[("Cargo.toml", &package("units")), ("src/lib.rs", "pub fn name() -> &'static str {\n    \"meter\"\n}\n")]);
        replace(&folder.join("src/main.rs"), "\"no unit\"", "units::name()");
    });
    until_shown(&project, "meter");
    let project = start_again(project, "", |folder| {
        std::fs::remove_dir_all(folder.join("units")).unwrap();
        replace(&folder.join("src/main.rs"), "units::name()", "\"no unit any more\"");
    });
    until_shown(&project, "no unit any more");
}
