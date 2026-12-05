//! What a client's `build.rs` calls.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gogo_ui::{BuildOptions, EmbedPaths};

/// File `pages` writes into build's output folder. `built_pages!` includes
/// it.
pub const BUILT_PAGES_FILE: &str = "turbodot_pages.rs";

/// Compiles every `.gogo` page in `folder` (folder of the crate being
/// built) into that crate's `ui` module. One line in `build.rs`:
///
/// ```text
/// fn main() { turbodot::build::pages("ui"); }
/// ```
///
/// Needed so a page costs nothing at program start, and a mistake in a
/// page stops build with file and line.
///
/// Path a page writes as `res://assets/x.ttf` is read from crate's own
/// folder: `<crate>/assets/x.ttf`.
///
/// WARNING: stops build script with exit code 1 when a page does not
/// compile, after printing gogo's errors.
pub fn pages(folder: &str) {
    if let Err(why) = write_pages(folder) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

/// Writes built pages into a file to check in, for a crate with no build
/// script. A test of that crate calls it:
///
/// ```text
/// turbodot::build::pages_to_check_in(Path::new(env!("CARGO_MANIFEST_DIR")), "tests/pages", &out)
/// ```
///
/// Needed for a crate that is published: Storvald's published crates have
/// no build script, so pages their own tests show are built here, checked
/// in, and a test fails when the checked-in file differs from what this
/// writes now.
///
/// Each font and picture is named from the crate's folder
/// (`EmbedPaths::FromCrate`), so the file reads the same on every PC and in
/// the crate's package. Path a page writes as `res://tests/x.ttf` is
/// `<crate_dir>/tests/x.ttf`.
///
/// Returns gogo's errors, or that a file could not be read or written.
pub fn pages_to_check_in(crate_dir: &Path, folder: &str, out: &Path) -> Result<(), String> {
    write_built(crate_dir, folder, out, EmbedPaths::FromCrate)
}

/// Writes built pages for a build script, then `BUILT`.
///
/// Returns gogo's errors, or that cargo named no crate folder or no output
/// folder.
fn write_pages(folder: &str) -> Result<(), String> {
    let crate_dir: PathBuf = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").map_err(|_| "`turbodot::build::pages` is called from a build script: cargo names no crate folder here")?);
    let out: PathBuf = PathBuf::from(std::env::var("OUT_DIR").map_err(|_| "`turbodot::build::pages` is called from a build script: cargo names no output folder here")?).join(BUILT_PAGES_FILE);
    // Page added to folder: cargo builds program again.
    println!("cargo:rerun-if-changed={}", crate_dir.join(folder).display());
    write_built(&crate_dir, folder, &out, EmbedPaths::Absolute)
}

/// Writes built pages into `out`, then `BUILT`, which a `Program` starts
/// from. `embed_paths` names files the same way in both: each font and
/// picture, and `BUILT`'s page folder.
///
/// Returns gogo's errors, or that a file could not be read or written.
fn write_built(crate_dir: &Path, folder: &str, out: &Path, embed_paths: EmbedPaths) -> Result<(), String> {
    let dir: PathBuf = crate_dir.join(folder);
    gogo_ui::build_pages(&dir, out, BuildOptions { gogo_path: "turbodot::gogo", embed_paths, ..BuildOptions::new(crate_dir) })?;
    let mut source: String = std::fs::read_to_string(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let bar: &str = gogo_ui::EDIT_BAR_MODULE;
    let folder_as_code: String = match embed_paths {
        EmbedPaths::Absolute => format!("{:?}", dir.display().to_string().replace('\\', "/")),
        EmbedPaths::FromCrate => format!("concat!(env!(\"CARGO_MANIFEST_DIR\"), {:?})", format!("/{}", folder.replace('\\', "/"))),
    };
    let _ = write!(source, "/// What `turbodot::Program` starts from: this build's fonts and tables, the folder its pages came from, and gogo's edit bar as this build compiled it.\npub static BUILT: turbodot::Built = turbodot::Built {{ fonts: FONTS, tables: &BUILD, release_unused: RELEASE_UNUSED, folder: {folder_as_code}, has_depth_surface: HAS_DEPTH_SURFACE, edit_bar: turbodot::EditBarPage {{ page: &{bar}::PAGE, bar: {bar}::NAMES.bar, cut: {bar}::NAMES.cut, copy: {bar}::NAMES.copy, paste: {bar}::NAMES.paste, all: {bar}::NAMES.all }} }};\n");
    std::fs::write(out, source).map_err(|e| format!("{}: {e}", out.display()))
}

/// Declares module `ui` with pages built by `turbodot::build::pages`. One
/// line at top of a crate's `lib.rs` or `main.rs`:
///
/// ```text
/// turbodot::built_pages!();
/// ```
///
/// Each page is a module named after its file:
/// `ui::home_page::{PAGE, NAMES, Handler}` for `home_page.gogo`.
#[macro_export]
macro_rules! built_pages {
    () => {
        #[allow(dead_code, unused_imports, clippy::all)]
        pub mod ui {
            include!(concat!(env!("OUT_DIR"), "/turbodot_pages.rs"));
        }
    };
}
