//! The command that runs a project: what the button "Run" beside the project's
//! name types into a terminal.
//!
//! The project says it itself, in one line of `.storvald/run.txt`, such as
//! `cargo run`. Whoever makes the project writes it, Claude too
//! (`system/skills/new-project`), and Git carries it to the next PC.
//!
//! Needed in place of a guess from the project's files: a Godot game, a page
//! for the browser and a Rust program have one way to say it.

use std::path::Path;

/// The file, from the project's folder.
pub const FILE: &str = ".storvald/run.txt";

/// The command of the project in `folder`: the file's first line that says
/// something, and is no comment (`#`). `None`: it has none.
pub fn of(folder: &Path) -> Option<String> {
    let text: String = std::fs::read_to_string(folder.join(FILE)).ok()?;
    text.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_string)
}
