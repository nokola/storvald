//! What a session of `rinko run` and one of `rinko test` both say to a person in
//! a terminal.

use std::path::{Path, PathBuf};

use crate::project::{Mistake, MistakeKind};

/// Prints all mistakes there are now. `until_fixed`: what Rinko does as long as
/// they hold it up (`is_held`).
pub fn mistakes(mistakes: &[Mistake], is_held: bool, until_fixed: &str) {
    mistakes.iter().for_each(show_mistake);
    match (mistakes.is_empty(), is_held) {
        (true, _) => eprintln!("rinko: no mistakes any more"),
        (false, true) => eprintln!("rinko {until_fixed} until this is fixed"),
        (false, false) => {}
    }
}

/// Prints what is wrong, and where.
fn show_mistake(mistake: &Mistake) {
    let Mistake { file, line, column, text, function, kind } = mistake;
    let place: String = if *line == 0 { String::new() } else { format!("{}:{line}:{column}: ", path(file)) };
    let of: String = function.as_deref().map(|name| format!(" (in `{name}`)")).unwrap_or_default();
    match kind {
        MistakeKind::Limit => eprintln!("{place}Rinko can't run {text}{of}"),
        MistakeKind::Waits | MistakeKind::Runs => eprintln!("{place}{text}{of}"),
    }
}

/// The path from the folder the person is in.
pub fn path(file: &Path) -> String {
    let here: Option<PathBuf> = std::env::current_dir().ok();
    here.and_then(|here| file.strip_prefix(here).ok()).unwrap_or(file).display().to_string()
}
