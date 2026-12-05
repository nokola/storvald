//! The loop's test page as checked in (`tests/loop_page/built.rs`) is what
//! its `.gogo` file builds into now.
//!
//! Needed because the crate has no build script (a crate Storvald
//! publishes has none): the loop's own tests (`src/start.rs`) include the
//! checked-in file, so a page edited without building it again would test
//! the old page.

use std::path::{Path, PathBuf};

/// Fails when `tests/loop_page/built.rs` differs from what the page builds
/// into now. With `TURBODOT_WRITE_LOOP_PAGE=1` it writes the file instead:
/// `cargo test --test loop_page` in this crate's folder.
#[test]
fn built_loop_page_is_current() {
    let crate_dir: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let checked_in: PathBuf = crate_dir.join("tests").join("loop_page").join("built.rs");
    let fresh: PathBuf = std::env::temp_dir().join(format!("turbodot_loop_page_{}.rs", std::process::id()));
    turbodot::build::pages_to_check_in(crate_dir, "tests/loop_page", &fresh).expect("the loop's test page builds");
    let now: String = std::fs::read_to_string(&fresh).expect("the built page was written");
    let _ = std::fs::remove_file(&fresh);
    if std::env::var_os("TURBODOT_WRITE_LOOP_PAGE").is_some() {
        std::fs::write(&checked_in, &now).expect("tests/loop_page/built.rs can be written");
        return;
    }
    let was: String = std::fs::read_to_string(&checked_in).unwrap_or_default();
    assert!(was == now, "tests/loop_page/built.rs is out of date: write it again with TURBODOT_WRITE_LOOP_PAGE=1 and `cargo test --test loop_page` in this crate's folder");
}
