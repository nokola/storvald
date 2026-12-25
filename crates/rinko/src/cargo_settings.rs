//! What cargo and rustc go by that no `Cargo.toml` says: cargo's settings files,
//! and names in the environment.

use std::fs;
use std::path::{Path, PathBuf};

use crate::written::number_of;

/// The folder and those it is in.
pub fn folders_up(folder: &Path) -> Vec<PathBuf> {
    let folder: PathBuf = std::path::absolute(folder).unwrap_or_default();
    folder.ancestors().map(Path::to_path_buf).collect()
}

/// Where cargo looks for its settings, the nearest first.
pub fn files_for(folder: &Path) -> Vec<PathBuf> {
    let home: Option<PathBuf> = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".cargo")));
    let folders = folders_up(folder).into_iter().map(|folder| folder.join(".cargo")).chain(home);
    folders.flat_map(|folder| ["config.toml", "config"].map(|name| folder.join(name))).collect()
}

/// The names that count, with what they are set to.
pub fn environment() -> Vec<(String, String)> {
    const NAMES: [&str; 8] = ["CARGO_BUILD_", "CARGO_ENCODED_RUSTFLAGS", "CARGO_HOME", "CARGO_PROFILE_", "CARGO_TARGET_", "RUSTC", "RUSTFLAGS", "RUSTUP_TOOLCHAIN"];
    let mut environment: Vec<(String, String)> = std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))).filter(|(name, _)| NAMES.iter().any(|start| name.starts_with(start))).collect();
    environment.sort_unstable();
    environment
}

/// All of it, for a cargo that works in this folder, as one number.
pub fn number_for(folder: &Path) -> u64 {
    // With its place: a file can name another by a path that begins there.
    let files: Vec<(PathBuf, Vec<u8>)> = files_for(folder).into_iter().filter_map(|file| fs::read(&file).ok().map(|bytes| (file, bytes))).collect();
    number_of(&(files, environment()))
}
