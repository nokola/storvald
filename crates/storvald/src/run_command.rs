//! The command that runs a project: what the button "Run" beside the project's
//! name starts, in a terminal.
//!
//! The project says it itself, in one line of `.storvald/run.txt`, such as
//! `cargo run`. Whoever makes the project writes it, Claude too
//! (`system/skills/new-project`), and Git carries it to the next PC.
//!
//! Needed in place of a guess from the project's files: a Godot game, a page
//! for the browser and a Rust program have one way to say it.

use std::path::Path;

use crate::claude_code::ProgramStart;
use crate::programs::shell_in;

/// The file, from the project's folder.
pub const FILE: &str = ".storvald/run.txt";

/// The command of the project in `folder`: the file's first line that says
/// something, and is no comment (`#`). `None`: it has none.
pub fn of(folder: &Path) -> Option<String> {
    let text: String = std::fs::read_to_string(folder.join(FILE)).ok()?;
    text.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_string)
}

/// The start of `command` in the project's folder, in the PC's own shell, as
/// the person would type it there.
pub fn start(folder: &Path, command: &str) -> ProgramStart {
    let mut start: ProgramStart = shell_in(folder);
    let words: &[&str] = if cfg!(windows) { &["-NoLogo", "-Command"] } else { &["-c"] };
    start.args = words.iter().copied().chain([command]).map(str::to_string).collect();
    start
}
