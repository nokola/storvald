//! The small projects that these tests open, each in a folder of its own. Every
//! test program that opens one has this module.

#![allow(dead_code, reason = "no test program uses all of it")]

pub mod live;

use std::path::{Path, PathBuf};

/// The folder of the project with this name.
pub fn folder_of(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// Where cargo builds the project in this folder.
pub fn target_of(folder: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| folder.join("target"), PathBuf::from)
}

/// The `Cargo.toml` of a crate that belongs to a project.
pub fn package(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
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
