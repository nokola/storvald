//! Where a program's Rust code hears a handler of one of its pages: the line
//! `Handler::SavePressed => …` for `on:activate=SavePressed`. Ctrl+click and
//! F12 in the page's text go there (`file_page::names`).
//!
//! Found by its words alone, with no Rust compiler: the name after
//! `Handler::`, in the file that names the page's module.

use std::path::{Path, PathBuf};

use crate::file_page::PlaceToShow;
use crate::gogo_names::NamePlace;
use crate::preview_page::compiled::workspace_of;
use crate::project_files::{LEFT_OUT, folder_of, key_of};

/// How likely a file's line is the one that hears a handler: the later
/// fields count when those before are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Likely {
    /// The file names the page's module (`ui::menu_page::{Handler, …}`).
    /// Needed because two pages may each have a `Handler::BackPressed`.
    is_of_page: bool,
    /// The line has what the handler does (`=>`): it does not only name it.
    is_arm: bool,
    /// The file is no test.
    is_program: bool,
}

/// The line that hears `handler` (`SavePressed`) of the page `page` of the
/// project in `project`: in the page's own crate first, then in its workspace.
///
/// `None`: no Rust code says it.
///
/// WARNING: reads every Rust file there: call it on a thread.
pub fn find(project: &Path, page: &str, handler: &str) -> Option<NamePlace> {
    let folder: PathBuf = project.join(folder_of(page));
    let own_crate: Option<&Path> = folder.ancestors().take_while(|at| at.starts_with(project)).find(|at| at.join("Cargo.toml").is_file());
    let workspace: Option<&Path> = workspace_of(&folder).filter(|at| at.starts_with(project));
    let module: String = format!("::{}::", page.rsplit('/').next().unwrap_or(page).split('.').next().unwrap_or_default());
    let mut best: Option<(Likely, PathBuf, u32)> = None;
    for place in [own_crate, workspace].into_iter().flatten() {
        for file in rust_files(place) {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let Some((line, is_arm)) = line_of(&text, handler) else { continue };
            let is_program: bool = !key_of(project, &file).is_some_and(|key| key.contains("/tests/") || key.starts_with("tests/") || key.ends_with("/tests.rs"));
            let likely: Likely = Likely { is_of_page: text.contains(&module), is_arm, is_program };
            if best.as_ref().is_none_or(|(before, _, _)| likely > *before) {
                best = Some((likely, file, line));
            }
        }
        // The page's own code is found: the rest of the workspace has none
        // that fits better.
        if best.as_ref().is_some_and(|(likely, _, _)| likely.is_of_page && likely.is_arm) {
            break;
        }
    }
    let (_, file, line) = best?;
    Some(NamePlace { file: Some(key_of(project, &file)?), line: Some(PlaceToShow::Name { line, name: handler.to_string() }), sort: String::new() })
}

/// The Rust files in `folder`, by name. What Git ignores is passed: a build's
/// output.
fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let walk = ignore::WalkBuilder::new(folder).ignore(false).require_git(false).filter_entry(|entry| entry.file_name() != LEFT_OUT).build();
    let mut files: Vec<PathBuf> = walk.filter_map(Result::ok).map(|entry| entry.into_path()).filter(|path| path.extension().is_some_and(|ending| ending == "rs")).collect();
    files.sort();
    files
}

/// The line of `text`, from 1, that says `handler` after `Handler::` (or
/// `MenuHandler::`, a name some files give it), and whether it says what the
/// handler does. The first that does, else the first.
fn line_of(text: &str, handler: &str) -> Option<(u32, bool)> {
    let said: String = format!("Handler::{handler}");
    // Most files say none.
    if !text.contains(&said) {
        return None;
    }
    let is_whole = |line: &str| line.match_indices(&said).any(|(at, _)| !line[at + said.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_'));
    let mut lines = text.lines().zip(1..).filter(|(line, _)| !line.trim_start().starts_with("//") && is_whole(line)).map(|(line, number)| (number, line.contains("=>")));
    let first: (u32, bool) = lines.next()?;
    if first.1 { Some(first) } else { lines.find(|(_, is_arm)| *is_arm).or(Some(first)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handler_is_heard_where_it_is_matched() {
        let text: &str = "// Handler::Save => is below\nuse crate::ui::menu::Handler;\nlet all = [Handler::SaveAll, Handler::Save];\nmatch handler {\n    Handler::SaveAll => a(),\n    Handler::Save => b(),\n    MenuHandler::Open(id) | Handler::Close => c(),\n}\n";
        assert_eq!(line_of(text, "Save"), Some((6, true)), "not the comment, `SaveAll` or the list");
        assert_eq!((line_of(text, "Open"), line_of(text, "Close"), line_of(text, "Sav")), (Some((7, true)), Some((7, true)), None));
        assert_eq!(line_of("let all = [Handler::Save];\n", "Save"), Some((1, false)));
    }

    /// Of two pages with a handler of one name, each leads to its own code: also
    /// in another crate of the workspace, and past a test that says it too.
    #[test]
    fn each_page_has_its_own_code() {
        let project: PathBuf = std::env::temp_dir().join(format!("storvald_handlers_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        let write = |path: &str, text: &str| {
            let file: PathBuf = project.join(path);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
            std::fs::write(file, text).expect("written");
        };
        write("Cargo.toml", "[workspace]\n");
        write("crates/app/Cargo.toml", "[package]\n");
        write("crates/app/src/first.rs", "use crate::ui::first::{Handler, NAMES};\nHandler::Back => first(),\n");
        write("crates/app/src/second.rs", "use crate::ui::second::{Handler, NAMES};\n\nHandler::Back => second(),\n");
        write("crates/app/tests/a.rs", "use app::ui::second::Handler;\nHandler::Back => tested(),\n");
        write("crates/other/src/third.rs", "use app::ui::third::Handler;\nHandler::Back => third(),\nHandler::Only => only(),\n");
        write("target/debug/copy.rs", "use app::ui::fourth::Handler;\nHandler::Gone => copy(),\n");
        write(".gitignore", "target\n");
        let at = |page: &str, handler: &str| find(&project, page, handler).map(|place| match (place.file, place.line) {
            (Some(file), Some(PlaceToShow::Name { line, name })) => format!("{file}:{line} {name}"),
            other => format!("{other:?}"),
        });
        assert_eq!(at("crates/app/ui/first.gogo", "Back").as_deref(), Some("crates/app/src/first.rs:2 Back"));
        assert_eq!(at("crates/app/ui/pages/second.gogo", "Back").as_deref(), Some("crates/app/src/second.rs:3 Back"));
        assert_eq!(at("crates/app/ui/third.gogo", "Back").as_deref(), Some("crates/other/src/third.rs:2 Back"));
        assert_eq!(at("crates/app/ui/parts.gogo", "Only").as_deref(), Some("crates/other/src/third.rs:3 Only"), "of a widget: the page that places it hears it");
        assert_eq!(at("crates/app/ui/fourth.gogo", "Gone"), None, "a build's copy");
        let _ = std::fs::remove_dir_all(&project);
    }
}
