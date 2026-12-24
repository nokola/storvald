//! `BuildOptions::numbers`: a build for a program that runs keeps the numbers
//! of the build before it.

use std::path::{Path, PathBuf};

use gogo_ui::{BuildOptions, NumbersFile, build_pages};

/// A scratch folder standing in for a crate, with a picture for each name.
fn crate_folder(tag: &str, pictures: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gogo_kept_numbers_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("ui")).unwrap();
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    for picture in pictures {
        std::fs::write(dir.join("assets").join(format!("{picture}.png")), b"png bytes stand-in").unwrap();
    }
    dir
}

/// Builds a page of these lines, and returns the lines of the built file that
/// hold `what`.
fn built(dir: &Path, lines: &str, is_program_running: bool, what: &str) -> Vec<String> {
    std::fs::write(dir.join("ui").join("page.gogo"), format!("View v {{\n{lines}}}\n")).unwrap();
    let out: PathBuf = dir.join("pages.rs");
    let numbers: PathBuf = dir.join("pages.numbers");
    build_pages(&dir.join("ui"), &out, BuildOptions { numbers: Some(NumbersFile { path: &numbers, is_program_running }), ..BuildOptions::new(dir) }).unwrap();
    std::fs::read_to_string(&out).unwrap().lines().filter(|line| line.contains(what)).map(|line| line.trim().to_string()).collect()
}

const FIRST: &str = "    Image b source=\"res://assets/b.png\"\n    Label ok text=\"OK\"/ok\n    Image c source=\"res://assets/c.png\"\n";
/// `b` and `/ok` are gone, `a` and `/Ok`, whose Rust name is that of `/ok`,
/// are new and first.
const SECOND: &str = "    Image a source=\"res://assets/a.png\"\n    Label fine text=\"Fine\"/Ok\n    Image c source=\"res://assets/c.png\"\n";

#[test]
fn a_running_program_finds_its_pictures_and_texts_by_the_numbers_it_has() {
    let dir: PathBuf = crate_folder("pictures", &["a", "b", "c"]);
    let names = |lines: Vec<String>| -> Vec<String> { lines.iter().map(|line| line.split('"').nth(1).unwrap_or_default().to_string()).collect() };
    assert_eq!(names(built(&dir, FIRST, false, "(\"res://assets")), ["res://assets/b.png", "res://assets/c.png"]);

    // Its file is gone with it, and that is no error.
    std::fs::remove_file(dir.join("assets").join("b.png")).unwrap();
    let pictures: Vec<String> = built(&dir, SECOND, true, "(\"res://assets");
    assert!(pictures[0].starts_with("(\"res://assets/b.png\", None)"), "{pictures:?}");
    assert_eq!(names(pictures), ["res://assets/b.png", "res://assets/c.png", "res://assets/a.png"]);
    assert_eq!(names(built(&dir, SECOND, true, "=> Some(Key::")).last().map(String::as_str), Some("Ok"));
    let texts: Vec<String> = built(&dir, SECOND, true, " = ");
    assert!(texts.contains(&"Gone0 = 0,".to_string()), "{texts:?}");

    assert_eq!(names(built(&dir, SECOND, false, "(\"res://assets")), ["res://assets/a.png", "res://assets/c.png"], "numbers start anew with the program");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The code a build writes names a node by the number it had, and the page it
/// writes beside it says how its nodes lie.
#[test]
fn a_running_program_finds_its_nodes_by_the_numbers_it_has() {
    let dir: PathBuf = crate_folder("nodes", &[]);
    let labels = |names: &[&str]| -> String { names.iter().map(|name| format!("    Label {name} text=\"{name}\"\n")).collect() };
    let names = |lines: Vec<String>| -> Vec<String> { lines.into_iter().filter(|line| line.ends_with("),")).take_while(|line| !line.starts_with("gogo_edit_bar")).collect() };
    assert_eq!(names(built(&dir, &labels(&["b", "c"]), false, ": NodeId::new(")), ["v: NodeId::new(0),", "b: NodeId::new(1),", "c: NodeId::new(2),"]);
    assert_eq!(names(built(&dir, &labels(&["a", "b", "c"]), true, ": NodeId::new(")), ["v: NodeId::new(0),", "a: NodeId::new(3),", "b: NodeId::new(1),", "c: NodeId::new(2),"]);
    let reshaped: Vec<String> = built(&dir, &labels(&["a", "c"]), true, "reshaped: Some(");
    assert_eq!(reshaped.len(), 1);
    // 4 is the hidden Check a text's tasks are copied from.
    assert!(reshaped[0].contains("children: &[NodeId::new(3), NodeId::new(2)], order: &[NodeId::new(0), NodeId::new(3), NodeId::new(2), NodeId::new(4), NodeId::new(1)], gone: &[(NodeId::new(1), Label, \"b\")]"), "{reshaped:?}");
    assert_eq!(names(built(&dir, &labels(&["a", "c"]), false, ": NodeId::new(")), ["v: NodeId::new(0),", "a: NodeId::new(1),", "c: NodeId::new(2),"]);
    let _ = std::fs::remove_dir_all(&dir);
}
