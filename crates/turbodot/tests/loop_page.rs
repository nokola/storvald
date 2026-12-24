//! The test pages as checked in (`tests/loop_page/built.rs`,
//! `tests/live_page/*.rs`) are what their `.gogo` files build into now.
//!
//! Needed because the crate has no build script (a crate Storvald
//! publishes has none): the crate's own tests (`src/start.rs`,
//! `src/live/tests/new_nodes.rs`) include the checked-in files, so a page
//! edited without building it again would test the old page.

use std::path::{Path, PathBuf};

use turbodot::build::{numbered_pages_to_check_in, pages_to_check_in};
use turbodot::gogo::NumbersFile;

/// Fails when a checked-in file differs from what its page builds into now.
/// With `TURBODOT_WRITE_LOOP_PAGE=1` it writes the files instead:
/// `cargo test --test loop_page` in this crate's folder.
#[test]
fn built_test_pages_are_current() {
    let crate_dir: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    check("loop_page/built.rs", |out| pages_to_check_in(crate_dir, "tests/loop_page", out));
    // The second build is for a program that runs with the first one.
    let numbers: PathBuf = std::env::temp_dir().join(format!("turbodot_live_page_{}.numbers", std::process::id()));
    for (name, is_program_running) in [("first", false), ("second", true)] {
        let numbers = NumbersFile { path: &numbers, is_program_running };
        check(&format!("live_page/{name}.rs"), |out| numbered_pages_to_check_in(crate_dir, &format!("tests/live_page/{name}"), out, numbers));
    }
    let _ = std::fs::remove_file(&numbers);
}

fn check(name: &str, build: impl FnOnce(&Path) -> Result<(), String>) {
    let checked_in: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name);
    let fresh: PathBuf = std::env::temp_dir().join(format!("turbodot_{}_{}.rs", name.replace(['/', '.'], "_"), std::process::id()));
    build(&fresh).expect("the test page builds");
    let now: String = std::fs::read_to_string(&fresh).expect("the built page was written");
    let _ = std::fs::remove_file(&fresh);
    if std::env::var_os("TURBODOT_WRITE_LOOP_PAGE").is_some() {
        std::fs::write(&checked_in, &now).expect("the checked-in file can be written");
        return;
    }
    let was: String = std::fs::read_to_string(&checked_in).unwrap_or_default();
    assert!(was == now, "tests/{name} is out of date: write it again with TURBODOT_WRITE_LOOP_PAGE=1 and `cargo test --test loop_page` in this crate's folder");
}
