//! The box of Ctrl+P: goes to a file of any open project by letters of its
//! name. Picture: `ui/go_to_page.gogo`.
//!
//! The page in whose box it shows opens the file: a project's page
//! (`ProjectPage::go_to_found`), the window's own page while Home shows
//! (`ShellPage::go_to_found`), or that of the Settings window
//! (`SettingsWindowPage::go_to_found`).

use std::path::{Path, PathBuf};

use turbodot::gogo::{ImageKey, Key, Mods};
use turbodot::prelude::*;

use crate::AppState;
use crate::pane_kind::{guest_path, project_and_path};
use crate::project_page::ProjectPage;
use crate::settings_window_page::SettingsWindowPage;
use crate::shell_page::ShellPage;
use crate::ui::go_to_page::{Handler, NAMES, PAGE};

/// The key the boxes keep the page under.
pub(crate) const GO_TO_KEY: &str = "go to";

/// Whether `key`, pressed with `mods` held, asks for the box: Ctrl+P.
///
/// Needed in one place because each page that hears every key hands this one
/// on: a terminal, and the program that runs live.
pub(crate) fn is_go_to_key(key: Key, mods: Mods) -> bool {
    matches!(key, Key::Char('p' | 'P')) && mods.ctrl && !mods.alt
}

/// How many files the box lists at most: more than its height shows, and few
/// enough that a letter typed lists them at once.
pub(crate) const GO_TO_ROWS: usize = 50;

/// How the path of a file answers the letters typed, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Answers {
    /// Its own name has them side by side.
    NameAsTyped,
    /// Its own name has them in their order.
    Name,
    /// Its folders and its name together have them side by side.
    PathAsTyped,
    Path,
}

/// How well a file answers the letters typed: the lower, the higher it is
/// listed.
///
/// Gotcha: a file of another project than the one the person is in comes
/// after those of that one which answer in the same way, not after all of
/// them. So `dock.rs` typed in full finds the only file with that name, also
/// when the project in use has a `do_checks.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank {
    answers: Answers,
    is_of_other_project: bool,
    /// How many letters lie between the first found and the last.
    gaps: usize,
    path_len: usize,
}

/// The letters typed in the box, with no spaces: those count for nothing.
pub struct Letters(Vec<u8>);

impl Letters {
    pub fn of(typed: &str) -> Letters {
        Letters(typed.bytes().filter(|byte| !byte.is_ascii_whitespace()).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How well the file at `path` answers them.
    ///
    /// Returns `None` when the path does not have them in their order.
    pub fn rank(&self, path: &str, is_of_other_project: bool) -> Option<Rank> {
        let name: &str = path.rsplit('/').next().unwrap_or(path);
        let rank = |answers: Answers, gaps: usize| Rank { answers, is_of_other_project, gaps, path_len: path.len() };
        if let Some(gaps) = self.gaps_in(name) {
            return Some(rank(if gaps == 0 { Answers::NameAsTyped } else { Answers::Name }, gaps));
        }
        self.gaps_in(path).map(|gaps| rank(if gaps == 0 { Answers::PathAsTyped } else { Answers::Path }, gaps))
    }

    /// Where they are in `text`, each after the one before, with no notice
    /// of capitals in A to Z: how many letters lie between the first found
    /// and the last that are not among them.
    ///
    /// Returns `None` when a letter is not there in its order.
    fn gaps_in(&self, text: &str) -> Option<usize> {
        let text: &[u8] = text.as_bytes();
        let mut at: usize = 0;
        let mut first: Option<usize> = None;
        for letter in &self.0 {
            let found: usize = at + text[at..].iter().position(|byte| byte.eq_ignore_ascii_case(letter))?;
            first.get_or_insert(found);
            at = found + 1;
        }
        Some(first.map_or(0, |first| at - first - self.0.len()))
    }
}

/// A file the box lists.
pub(crate) struct Found {
    /// `None`: no letters are typed.
    pub rank: Option<Rank>,
    /// Its path in its project.
    pub path: String,
    pub icon: ImageKey,
}

/// The page of the box.
pub struct GoToPage {
    /// The folders of the projects whose files come first: the one the person is
    /// in, of the pane that had the keyboard, or each that shows when none has
    /// it.
    first: Vec<PathBuf>,
    /// The box showed in this frame: its field takes the keyboard after the
    /// layout that shows it (`Host::focus`).
    is_focus_due: bool,
    /// How many open projects are not looked through yet: their files come
    /// into the list as they are.
    unknown_count: usize,
}

impl GoToPage {
    pub fn new(first: Vec<PathBuf>) -> GoToPage {
        GoToPage { first, is_focus_due: true, unknown_count: 0 }
    }

    /// Has every open project looked through. Returns how many are not yet.
    fn look_through_projects(host: &mut Host<AppState>) -> usize {
        let mut unknown_count: usize = 0;
        host.with_every_page(|project: &mut ProjectPage, _| unknown_count += usize::from(!project.look_through_for_go_to()));
        unknown_count
    }

    /// Lists the files that answer the letters in the field, the best first
    /// and picked; with no letters, the files opened last. Of a project that
    /// was not looked through yet, only the files opened are known.
    fn show_files(&mut self, host: &mut Host<AppState>) {
        let letters: Letters = Letters::of(host.ui.text_of(NAMES.letters).unwrap_or_default());
        let mut found: Vec<(Found, String, PathBuf)> = Vec::new();
        let mut project_count: usize = 0;
        // How many of `found` are files of `first`.
        let mut count_of_first: usize = 0;
        host.with_every_page(|project: &mut ProjectPage, _| {
            project_count += 1;
            let (folder, name): (PathBuf, String) = (project.folder().to_path_buf(), crate::home_page::project_name(project.folder()));
            let is_other: bool = !self.first.contains(&folder);
            let files: Vec<Found> = project.files_to_go_to(&letters, is_other);
            let files = files.into_iter().map(|file| (file, name.clone(), folder.clone()));
            // With no letters each project has its own order: those of `first`
            // come first, one project after another as their tabs lie.
            if is_other {
                found.extend(files);
            } else {
                let count_before: usize = found.len();
                found.splice(count_of_first..count_of_first, files).for_each(drop);
                count_of_first += found.len() - count_before;
            }
        });
        found.sort_by_key(|(file, _, _)| file.rank);
        found.truncate(GO_TO_ROWS);
        host.ui.set_text(NAMES.nothing, if self.unknown_count > 0 { "Looking through your projects…" } else { "No matching files" });
        let keys: Vec<String> = found.iter().map(|(file, _, folder)| guest_path(folder, &file.path)).collect();
        let items: Vec<Item> = found
            .into_iter()
            .zip(&keys)
            .map(|((file, project, _), key)| {
                let (folder, name): (&str, &str) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
                // With one project open nobody asks whose the file is.
                let folder: String = match (project_count > 1, folder) {
                    (false, folder) => folder.to_string(),
                    (true, "") => project,
                    (true, folder) => format!("{project}/{folder}"),
                };
                Item::Record(vec![
                    ("key".to_string(), ItemValue::Str(key.clone())),
                    ("name".to_string(), ItemValue::Str(name.to_string())),
                    ("icon".to_string(), ItemValue::Picture(file.icon)),
                    ("folder".to_string(), ItemValue::Str(folder)),
                ])
            })
            .collect();
        host.ui.set_items(NAMES.rows, &items).expect("each file is listed once");
        let first: Vec<ItemKey> = keys.first().map(|key| ItemKey::from(key.as_str())).into_iter().collect();
        // An error: more than one key, which this is not.
        let _ = host.ui.set_selected(NAMES.files, &first);
    }

    /// Goes to the file with the key `key` in the list.
    fn go_to(host: &mut Host<AppState>, key: &str) {
        let (project, path): (&Path, &str) = project_and_path(key, Path::new(""));
        let is_heard: bool = host.with_parent_page(|page: &mut ProjectPage, host| page.go_to_found(host, project, path))
            || host.with_parent_page(|page: &mut ShellPage, host| page.go_to_found(host, project, path))
            || host.with_parent_page(|page: &mut SettingsWindowPage, host| page.go_to_found(host, project, path));
        debug_assert!(is_heard, "a page that shows the box opens what was found");
    }
}

impl Page<AppState> for GoToPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.unknown_count = GoToPage::look_through_projects(host);
        self.show_files(host);
    }

    /// Lists the files of a project that was looked through since. The row
    /// the person picked stays picked while it is listed.
    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        if self.unknown_count == 0 {
            return;
        }
        let unknown_count: usize = GoToPage::look_through_projects(host);
        if std::mem::replace(&mut self.unknown_count, unknown_count) != unknown_count {
            let picked: Vec<ItemKey> = host.ui.selected_keys(NAMES.files);
            self.show_files(host);
            if picked.iter().any(|key| host.ui.row_for_key(NAMES.files, key).is_some()) {
                let _ = host.ui.set_selected(NAMES.files, &picked);
            }
        }
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.unknown_count > 0
    }

    /// Esc closes the box, by the page in whose box it shows.
    ///
    /// Needed here because a page opened under the box is asked before the
    /// page that shows the box: Esc would leave About and keep the box over
    /// Settings.
    ///
    /// Gotcha: asked while the box has the keyboard. The page that shows the
    /// box closes it at Esc while it has none.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        let is_heard: bool = host.with_parent_page(|page: &mut ProjectPage, host| page.close_go_to(host))
            || host.with_parent_page(|page: &mut ShellPage, host| _ = page.close_go_to(host))
            || host.with_parent_page(|page: &mut SettingsWindowPage, host| _ = page.close_go_to(host));
        debug_assert!(is_heard, "a page that shows the box closes it");
        Back::Stay
    }

    /// Gives the field the keyboard, once it is laid out.
    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_focus_due) {
            host.focus(NAMES.letters);
        }
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::LettersTyped => self.show_files(host),
            // Enter in the field: the file picked, the first listed until
            // Up or Down picks another. Only Enter comes here: the field
            // sends its other keys to the list.
            Handler::FilePicked => {
                if let Some(ItemKey::Str(key)) = host.ui.selected_keys(NAMES.files).into_iter().next() {
                    GoToPage::go_to(host, &key);
                }
            }
            // The field's `change` (Enter on new letters, the keyboard
            // leaving): the list followed the letters as they were typed.
            Handler::Letters => {}
            Handler::FilePressed(ItemKey::Str(key)) => GoToPage::go_to(host, &key),
            Handler::FilePressed(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The paths of `files`, a path and whether it is another project's, as
    /// `typed` lists them.
    fn listed<'a>(typed: &str, files: &[(&'a str, bool)]) -> Vec<&'a str> {
        let letters: Letters = Letters::of(typed);
        let mut found: Vec<(Rank, &str)> = files.iter().filter_map(|(path, is_other)| Some((letters.rank(path, *is_other)?, *path))).collect();
        found.sort();
        found.into_iter().map(|(_, path)| path).collect()
    }

    /// Red when a file whose own name has the letters comes after one that has
    /// them in its folders, or capitals and spaces count.
    #[test]
    fn a_files_own_name_comes_first() {
        assert_eq!(listed("PL n", &[("planets/moon.txt", false), ("pln/a.txt", false), ("docs/plan.md", false), ("readme.md", false)]), ["docs/plan.md", "pln/a.txt", "planets/moon.txt"]);
    }

    /// Red when a file of another project is listed over one that answers as
    /// well of the project the person is in, or under one that answers worse.
    #[test]
    fn the_project_in_use_comes_first_among_like_answers() {
        assert_eq!(listed("dock", &[("do_checks.rs", false), ("src/dock.rs", true), ("ui/dock_page.rs", false), ("dock/a.rs", true)]), ["ui/dock_page.rs", "src/dock.rs", "do_checks.rs", "dock/a.rs"]);
    }
}
