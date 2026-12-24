//! What a person in a terminal reads, whichever command runs.

use std::path::{Path, PathBuf};

use crate::project::Mistake;

/// Prints what is wrong, and where.
pub fn mistake(mistake: &Mistake) {
    let Mistake { file, line, column, text, function, is_limit } = mistake;
    let place: String = if *line == 0 { String::new() } else { format!("{}:{line}:{column}: ", path(file)) };
    let of: String = function.as_deref().map(|name| format!(" (in `{name}`)")).unwrap_or_default();
    match is_limit {
        true => eprintln!("{place}Rinko can't run {text}{of}"),
        false => eprintln!("{place}{text}{of}"),
    }
}

/// The path from the folder the person is in.
pub fn path(file: &Path) -> String {
    let here: Option<PathBuf> = std::env::current_dir().ok();
    here.and_then(|here| file.strip_prefix(here).ok()).unwrap_or(file).display().to_string()
}
