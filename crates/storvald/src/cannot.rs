//! What went wrong, in the same words on every page: what Storvald cannot do,
//! with the name of the thing, then the reason as a sentence of its own.

use std::borrow::Cow;
use std::fmt::Display;
use std::path::Path;

/// "Cannot delete `notes.md`. Access is denied."
///
/// `what`: what comes after "Cannot", with the thing's name. `why`: as the OS,
/// Git or Claude Code says it; "" when nobody does. The OS's own number is left
/// out.
pub fn cannot(what: impl Display, why: impl Display) -> String {
    let why: String = why.to_string();
    let why: &str = why.split(" (os error").next().unwrap_or_default().trim();
    let mut letters = why.chars();
    let Some(first) = letters.next() else { return format!("Cannot {what}.") };
    let end: &str = if why.ends_with(['.', '!', '?']) { "" } else { "." };
    format!("Cannot {what}. {}{}{end}", first.to_uppercase(), letters.as_str())
}

/// What the file or folder at `path` is called: `notes.md`.
pub fn name_at(path: &Path) -> Cow<'_, str> {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_is_a_sentence_of_its_own() {
        let denied = "Access is denied. (os error 5)";
        assert_eq!(cannot("delete `notes.md`", denied), "Cannot delete `notes.md`. Access is denied.");
        assert_eq!(cannot("save this setting", "the disk is full"), "Cannot save this setting. The disk is full.");
        assert_eq!(cannot("stop the agent", ""), "Cannot stop the agent.");
    }

    #[test]
    fn a_name_is_the_last_part_of_a_path() {
        assert_eq!(name_at(Path::new("docs/notes.md")), "notes.md");
    }
}
