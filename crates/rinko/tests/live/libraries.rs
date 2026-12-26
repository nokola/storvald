//! Code that calls functions of C libraries which the program had not loaded.

use std::process::Command;

use super::files::Saved;
use super::*;

const MAIN: &str = r#"
fn main() {
    loop {
        println!("says = {}", says());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn says() -> f64 {
    0.0
}
"#;

const NOTHING: &str = "fn says() -> f64 {\n    0.0\n}";

/// What `News::Mistakes` says next: lines, texts and kinds.
fn told(live: &Live) -> Vec<(u32, String, MistakeKind)> {
    match live.until(TIME_TO_CHANGE, |news| matches!(news, News::Mistakes { .. })) {
        News::Mistakes { mistakes, is_held: false } => mistakes.into_iter().map(|one| (one.line, one.text, one.kind)).collect(),
        other => panic!("{other:?}"),
    }
}

/// The mistake of a library that is not there.
fn no_library(line: u32, name: &str) -> (u32, String, MistakeKind) {
    let file: String = format!("{}{name}{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    (line, format!("cannot find library `{name}`: there is no `{file}`. Your app panics when it calls a function of `{name}`"), MistakeKind::Runs)
}

#[test]
fn a_save_links_to_a_library_of_the_system() {
    let mut live = Live::start("live-first-library", MAIN);
    live.until_printed("says = 0");
    // Not a part of any small program: how fast two clicks are a double click,
    // and a Bessel function.
    let (library, function, value): (&str, &str, &str) = match cfg!(windows) {
        true => ("user32", "safe fn GetDoubleClickTime() -> u32;", "f64::from(GetDoubleClickTime() / GetDoubleClickTime())"),
        false => ("m", "safe fn j0(of: f64) -> f64;", "j0(0.0)"),
    };
    live.edit(NOTHING, &format!("#[link(name = \"{library}\")]\nunsafe extern \"C\" {{\n    {function}\n}}\n\nfn says() -> f64 {{\n    {value}\n}}"));
    live.until_printed("says = 1");
}

/// Red when the program ends or keeps its old code, when nobody names the
/// library, or when the mistake outlives its cause.
#[test]
fn a_library_that_is_not_there_is_told_and_the_program_runs_on() {
    let mut live = Live::start("live-no-library", MAIN);
    live.until_printed("says = 0");
    live.edit(NOTHING, "#[link(name = \"no_such_library\")]\nunsafe extern \"C\" {\n    safe fn nothing() -> f64;\n}\n\nfn says() -> f64 {\n    if IS_ASKED { nothing() } else { 2.0 }\n}\n\nconst IS_ASKED: bool = std::hint::black_box(false);");
    assert_eq!(told(&live), [no_library(9, "no_such_library")]);
    live.until_printed("says = 2");

    live.edit("{ 2.0 }", "{ 3.0 }");
    assert_eq!(told(&live), [no_library(9, "no_such_library")]);
    live.until_printed("says = 3");
    live.edit("IS_ASKED: bool = std::hint::black_box(false)", "IS_ASKED: bool = std::hint::black_box(true)");
    let News::Panicked(panic) = live.until(TIME_TO_CHANGE, |news| matches!(news, News::Panicked(_))) else { unreachable!() };
    assert_eq!(panic.message, "there is no function in the system's libraries `nothing`");

    // The library alone is another one now: no function changed.
    live.edit("black_box(true)", "black_box(false)");
    live.until_changed();
    live.edit("no_such_library", if cfg!(windows) { "user32" } else { "m" });
    assert_eq!(told(&live), []);
}

/// A library in a folder that a build script names. On Windows a second file,
/// `counts.lib`, says that the function is in the DLL.
#[test]
fn a_library_of_a_build_script_is_loaded_once_it_is_there() {
    const SCRIPT: &str = "fn main() {\n    println!(\"cargo::rerun-if-changed=build.rs\");\n    println!(\"cargo::rustc-link-search=native={}/libraries/lib\", env!(\"CARGO_MANIFEST_DIR\"));\n    println!(\"cargo::rustc-link-lib=dylib=counts\");\n}\n";
    let main: String = MAIN.replace(NOTHING, "unsafe extern \"C\" {\n    safe fn counts() -> f64;\n}\n\nfn says() -> f64 {\n    if IS_THERE { counts() } else { 0.0 }\n}\n\nconst IS_THERE: bool = std::hint::black_box(false);");
    let libraries: PathBuf = folder_of("live-script-library").join("libraries");
    _ = std::fs::remove_dir_all(&libraries);
    let project = Saved::start("live-script-library", &main, &[("build.rs", SCRIPT)]);
    project.live.until_printed("says = 0");
    project.replace("src/main.rs", "{ 0.0 }", "{ 5.0 }");
    assert_eq!(told(&project.live), [no_library(9, "counts")]);
    project.live.until_printed("says = 5");

    write(&libraries.join("counts.rs"), "#[unsafe(no_mangle)]\npub extern \"C\" fn counts() -> f64 {\n    7.0\n}\n");
    let [in_lib, beside]: [PathBuf; 2] = ["lib", "bin"].map(|folder| libraries.join(folder));
    [&in_lib, &beside].iter().for_each(|folder| std::fs::create_dir_all(folder).unwrap());
    let file: PathBuf = if cfg!(windows) { beside } else { in_lib.clone() }.join(format!("{}counts{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX));
    let built = Command::new("rustc").args(["--crate-type=cdylib", "--edition=2024", "-o"]).arg(&file).arg(libraries.join("counts.rs")).status().unwrap();
    assert!(built.success());
    if cfg!(windows) {
        std::fs::rename(file.with_extension("dll.lib"), in_lib.join("counts.lib")).unwrap();
    }
    project.replace("src/main.rs", "black_box(false)", "black_box(true)");
    assert_eq!(told(&project.live), []);
    project.live.until_printed("says = 7");
}

/// Compiles `src/counts.c`, and has the crate linked to it.
const COMPILES_CODE: &str = "fn main() {\n    println!(\"cargo::rerun-if-changed=src/counts.c\");\n    cc::Build::new().file(\"src/counts.c\").compile(\"counts\");\n}\n";
const CC: &str = "[build-dependencies]\ncc = \"1\"\n";

/// Live code calls it through the crate, and by itself: also a function that no
/// compiled code calls.
#[test]
fn live_code_calls_the_c_code_of_a_compiled_crate() {
    const CODE: &str = "int counts_up(int from) {\n    return from + 1;\n}\n\nint counts_twice(int from) {\n    return from * 2;\n}\n";
    const COUNTS: &str = "unsafe extern \"C\" {\n    safe fn counts_up(from: i32) -> i32;\n    pub safe fn counts_twice(from: i32) -> i32;\n}\n\npub fn up(from: i32) -> i32 {\n    counts_up(from)\n}\n";
    let main: String = MAIN.replace("    0.0\n", "    f64::from(counts::up(1))\n");
    let dependencies: &str = "counts = { path = \"counts\" }\n\n[package.metadata.rinko]\ncompiled = [\"counts\"]\n";
    let manifest: String = package("counts") + CC;
    forget_players("live-c-code");
    let project = Saved::start_with("live-c-code", &main, dependencies, &[("counts/Cargo.toml", &manifest), ("counts/build.rs", COMPILES_CODE), ("counts/src/counts.c", CODE), ("counts/src/lib.rs", COUNTS)]);
    project.live.until_printed("says = 2");
    project.replace("src/main.rs", "counts::up(1)", "counts::counts_twice(10)");
    project.live.until_printed("says = 20");

    project.replace("counts/src/counts.c", "from * 2", "from * 3");
    let news = project.live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. }));
    assert!(matches!(&news, News::StartsAgain { why, .. } if why.starts_with("you changed `counts`")), "{news:?}");
    project.live.until_printed("says = 30");

    // It is live now, with its C code.
    project.replace("counts/src/counts.c", "from * 3", "from * 4");
    project.until_shown("says = 40");
}

/// Red when the program can't call it, when its library and its `main` count for
/// themselves, or when it has to start again for a change of the C code.
#[test]
fn the_c_code_of_ones_own_package_changes_as_it_is_saved() {
    const COUNTS: &str = "static int added;\n\nvoid counts_add(int more) {\n    added += more;\n}\n\nint counts_added(void) {\n    return added + 1;\n}\n";
    const LIBRARY: &str = "unsafe extern \"C\" {\n    safe fn counts_add(more: i32);\n}\n\npub fn add() {\n    counts_add(1);\n}\n";
    let main: String = MAIN.replace(NOTHING, "unsafe extern \"C\" {\n    safe fn counts_added() -> i32;\n}\n\nfn says() -> f64 {\n    if counts_added() < 5 {\n        live_own_c_code::add();\n    }\n    f64::from(counts_added())\n}");
    let project = Saved::start_with("live-own-c-code", &main, &format!("\n{CC}"), &[("build.rs", COMPILES_CODE), ("src/counts.c", COUNTS), ("src/lib.rs", LIBRARY)]);
    project.live.until_printed("says = 5");
    project.replace("src/counts.c", "added + 1", "added + 20");
    let news = project.live.until(TIME_TO_CHANGE, |news| matches!(news, News::Changed { .. } | News::StartsAgain { .. }));
    assert!(matches!(news, News::Changed { .. }), "{news:?}");
    project.live.until_printed("says = 20");

    // The linker finds no function that is in the Rust code.
    project.replace("src/counts.c", "int counts_added(void) {\n    return added", "int called_back(int);\n\nint counts_added(void) {\n    return called_back(added)");
    let told: Vec<(u32, String, MistakeKind)> = told(&project.live);
    let of_added = |(line, text, kind): &(u32, String, MistakeKind)| (*line, *kind) == (9, MistakeKind::Limit) && text.starts_with("`counts_added`: its code in `") && text.contains("called_back");
    assert!(told.iter().any(of_added), "{told:?}");
    // The program goes on with the code it had.
    project.replace("src/main.rs", "f64::from(counts_added())", "f64::from(counts_added()) * 2.0");
    project.live.until_printed("says = 40");
}
