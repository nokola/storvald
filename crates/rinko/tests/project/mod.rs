//! The small projects that these tests open, each in a folder of its own. Every
//! test program that opens one has this module.

#![allow(dead_code, reason = "no test program uses all of it")]

pub mod live;
pub mod window;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use rinko::project::Options;

/// The folder of the project with this name.
pub fn folder_of(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// Where the crates of these projects are built: once for all test programs, and
/// not among the person's own projects.
pub fn build_folder() -> PathBuf {
    folder_of("rinko-build")
}

pub fn options_of(folder: &Path) -> Options {
    Options { folder: folder.to_path_buf(), builds_in: Some(build_folder()), ..Options::default() }
}

/// Makes `folder_of(name)` a link to another folder, on Windows a junction: that
/// takes no rights. Returns the other one.
pub fn linked_folder(name: &str) -> PathBuf {
    let (link, folder): (PathBuf, PathBuf) = (folder_of(name), folder_of(&format!("{name}-folder")));
    std::fs::create_dir_all(&folder).unwrap();
    let is_linked = || link.canonicalize().is_ok_and(|to| to == folder.canonicalize().unwrap());
    if !is_linked() {
        // An older test made a folder of that name.
        _ = std::fs::remove_dir_all(&link);
        #[cfg(unix)]
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        // `cmd` takes a word with a `/` for an option.
        #[cfg(windows)]
        std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).args([&link, &folder].map(|path| std::path::absolute(path).unwrap())).output().unwrap();
    }
    assert!(is_linked(), "no link to {}", folder.display());
    folder
}

/// Where cargo builds the project in this folder.
pub fn target_of(folder: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| folder.join("target"), PathBuf::from)
}

/// Has the next start of this project compile its `compiled` crates.
///
/// Needed because a test writes them as they were before it ran last: they changed
/// since they were compiled, and would be live from the start.
pub fn forget_players(name: &str) {
    for folder in ["player", "player-without-live"] {
        _ = std::fs::remove_dir_all(target_of(&folder_of(name)).join("rinko").join(folder).join(name));
    }
}

/// The `Cargo.toml` of a crate that belongs to a project.
pub fn package(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
}

/// The same with another version for each run of the tests: nothing that earlier
/// runs did with such a crate counts.
pub fn new_package(name: &str) -> String {
    static VERSION: LazyLock<String> = LazyLock::new(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        format!("0.1.{}", now.as_nanos() as u64)
    });
    package(name).replace("0.1.0", &VERSION)
}

/// The `Cargo.toml` of a project. `dependencies`: lines for it, and for what
/// comes after them.
pub fn manifest(name: &str, dependencies: &str) -> String {
    format!("{}\n[dependencies]\n{dependencies}\n[workspace]\n", package(name))
}

/// Writes these files of a project, each with its text.
pub fn write_all(folder: &Path, files: &[(&str, &str)]) {
    files.iter().for_each(|(file, text)| write(&folder.join(file), text));
}

/// Leaves a file alone that has this text already.
///
/// Needed because cargo builds again for a file that is newer, while another
/// test may be reading what it built before.
pub fn write(file: &Path, text: &str) {
    if std::fs::read_to_string(file).ok().as_deref() != Some(text) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
}
