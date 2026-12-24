//! The code of a function does not depend on which one is made first.

use std::path::{Path, PathBuf};

use rinko::project::{Options, Project};
use rinko_player::message::Function;

/// `even` and `odd` call each other, and each is small enough to be copied.
const CIRCLE: &str = "
fn even(n: u32) -> bool {
    n == 0 || odd(n - 1)
}

fn odd(n: u32) -> bool {
    n != 0 && even(n - 1)
}
";

/// The functions of the circle, by name, of a program that calls `first` first.
fn made(first: &str, second: &str) -> Vec<Function> {
    let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("circle-{first}"));
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"circle\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n").unwrap();
    std::fs::write(folder.join("src/main.rs"), format!("{CIRCLE}\nfn main() {{\n    let n = std::hint::black_box(9);\n    println!(\"{{}} {{}}\", {first}(n), {second}(n));\n}}\n")).unwrap();
    let options = Options { folder, ..Options::default() };
    let mut project: Project = Project::open(&options, Some(Path::new(env!("CARGO_BIN_EXE_rinko"))), &|_| {}).unwrap();
    project.update();
    let mut functions: Vec<Function> = project.start().unwrap().code.functions;
    functions.retain(|one| one.name.contains("even") || one.name.contains("odd"));
    // Each program has a folder of its own.
    for one in &mut functions {
        one.file.clear();
        one.copied.iter_mut().for_each(|copied| copied.file.clear());
    }
    functions.sort_by(|a, b| a.name.cmp(&b.name));
    functions
}

#[test]
fn functions_that_call_each_other_are_the_same_whichever_comes_first() {
    let (even_first, odd_first) = (made("even", "odd"), made("odd", "even"));
    let names = |functions: &[Function]| functions.iter().map(|one| one.name.clone()).collect::<Vec<String>>();
    assert_eq!(names(&even_first), names(&odd_first));
    for (one, other) in even_first.iter().zip(&odd_first) {
        assert_eq!(one, other, "{}", one.name);
    }
}
