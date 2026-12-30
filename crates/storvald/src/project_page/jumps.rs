//! Back to where the person was before a jump (Alt+Left), and forward again
//! (Alt+Right), through the files of a project.
//!
//! A jump is what takes the person to another file, or to another place in
//! the same one by a name, a line's number or a box picked in a preview. A
//! caret moved by a click or the arrow keys is none.

use turbodot::gogo::SourceByte;
use turbodot::prelude::*;

use super::ProjectPage;
use crate::AppState;
use crate::file_page::{FilePage, PlaceToShow};
use crate::pane_kind::project_and_path;

/// How many places are kept each way: one more forgets the one left longest
/// ago.
const KEPT: usize = 50;

/// A place in an open file, to come back to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The file, by its path in the project; a chat or a terminal has one too.
    pub path: String,
    /// The caret in its text. `None`: nobody put one there, or it shows no text.
    pub caret: Option<SourceByte>,
}

impl Place {
    /// Whether it is `other`, or the same file with no caret known of one of
    /// them.
    fn is_like(&self, other: &Place) -> bool {
        self.path == other.path && (self.caret == other.caret || self.caret.is_none() || other.caret.is_none())
    }
}

/// The places the person left by a jump, and those they went back from.
#[derive(Debug, Default)]
pub struct Jumps {
    /// The last one left is the last.
    behind: Vec<Place>,
    ahead: Vec<Place>,
}

impl Jumps {
    /// The person leaves `place` by a jump. What was ahead is forgotten: they
    /// took another way.
    ///
    /// Said twice for one jump, by the file and by the project's page, it is
    /// one place, with the caret one of them knew.
    pub fn leave(&mut self, place: Place) {
        self.ahead.clear();
        match self.behind.last_mut().filter(|last| last.is_like(&place)) {
            Some(last) => last.caret = place.caret.or(last.caret),
            None => self.behind.push(place),
        }
        let too_many: usize = self.behind.len().saturating_sub(KEPT);
        self.behind.drain(..too_many);
    }

    /// Where Alt+Left (`is_back`), or Alt+Right, takes the person from `now`.
    /// Passes over what `can_show` says no to: a file that was deleted.
    ///
    /// Returns `None` at the end of the way.
    pub fn step(&mut self, is_back: bool, now: Option<Place>, can_show: impl Fn(&Place) -> bool) -> Option<Place> {
        let (from, to): (&mut Vec<Place>, &mut Vec<Place>) = if is_back { (&mut self.behind, &mut self.ahead) } else { (&mut self.ahead, &mut self.behind) };
        while let Some(place) = from.pop() {
            if can_show(&place) && now.as_ref().is_none_or(|now| !place.is_like(now)) {
                to.extend(now);
                return Some(place);
            }
        }
        None
    }

    /// The paths of all of them, for a file that has another one now.
    pub fn paths_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.behind.iter_mut().chain(&mut self.ahead).map(|place| &mut place.path)
    }
}

impl ProjectPage {
    /// The person leaves `place` by a jump the file's own page makes: the
    /// project's page cannot ask that one now.
    pub fn note_jump(&mut self, place: Place) {
        self.jumps.leave(place);
    }

    /// Puts the file at `path` in use, in place of the one before, which is a
    /// place to come back to.
    pub(super) fn use_file(&mut self, host: &mut Host<AppState>, path: String) {
        if self.file_in_use.as_ref() == Some(&path) {
            return;
        }
        if let Some(place) = self.place_now(host) {
            self.jumps.leave(place);
        }
        self.file_in_use = Some(path);
    }

    /// Where the person is: the file in use, and the caret in it.
    fn place_now(&self, host: &mut Host<AppState>) -> Option<Place> {
        let path: String = self.file_in_use.clone()?;
        let mut caret: Option<SourceByte> = None;
        if let Some((_, content)) = ProjectPage::box_of(host, &path) {
            host.with_child_page(content, |file: &mut FilePage, host| caret = file.caret(host));
        }
        Some(Place { path, caret })
    }

    /// Alt+Left (`is_back`) goes back to where the person was before the last
    /// jump, Alt+Right forward again.
    pub(super) fn walk_jumps(&mut self, host: &mut Host<AppState>, is_back: bool) {
        let now: Option<Place> = self.place_now(host);
        let mut jumps: Jumps = std::mem::take(&mut self.jumps);
        // Nothing opens a file of a project whose tab is closed.
        let is_project_open = |path: &str| host.app.tabs.projects.iter().any(|open| open.folder == project_and_path(path, &self.folder).0);
        let place: Option<Place> = jumps.step(is_back, now, |place| self.open_files.contains(&place.path) || (is_project_open(&place.path) && self.can_open(&place.path)));
        self.jumps = jumps;
        let Some(Place { path, caret }) = place else { return };
        // In use already: what is left now is no place to come back to once
        // more.
        self.file_in_use = Some(path.clone());
        self.show_in_tree(host, &path);
        self.go_to(host, path, caret.map(PlaceToShow::Caret));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(path: &str, caret: usize) -> Place {
        Place { path: path.to_string(), caret: Some(SourceByte(caret)) }
    }

    fn step(jumps: &mut Jumps, is_back: bool, now: Place) -> Option<Place> {
        jumps.step(is_back, Some(now), |place| place.path != "gone")
    }

    #[test]
    fn back_and_forward_go_the_same_way() {
        let mut jumps: Jumps = Jumps::default();
        jumps.leave(place("a", 5));
        jumps.leave(place("b", 7));
        assert_eq!(step(&mut jumps, true, place("c", 9)), Some(place("b", 7)));
        assert_eq!(step(&mut jumps, true, place("b", 8)), Some(place("a", 5)));
        assert_eq!(step(&mut jumps, true, place("a", 5)), None, "the first");
        assert_eq!(step(&mut jumps, false, place("a", 5)), Some(place("b", 8)), "where it was left");
        assert_eq!(step(&mut jumps, false, place("b", 8)), Some(place("c", 9)));
        assert_eq!(step(&mut jumps, false, place("c", 9)), None);
    }

    /// Red when a jump after a step back leaves the way it did not take, or a
    /// file that is gone stops the way.
    #[test]
    fn a_jump_begins_another_way() {
        let mut jumps: Jumps = Jumps::default();
        for left in ["a", "gone", "b"] {
            jumps.leave(place(left, 0));
        }
        assert_eq!(step(&mut jumps, true, place("c", 0)), Some(place("b", 0)));
        jumps.leave(place("b", 3));
        assert_eq!(step(&mut jumps, false, place("d", 0)), None);
        assert_eq!(step(&mut jumps, true, place("d", 0)), Some(place("b", 3)));
        assert_eq!(step(&mut jumps, true, place("b", 3)), Some(place("a", 0)), "past the one that is gone");
    }

    #[test]
    fn a_place_said_twice_is_one() {
        let mut jumps: Jumps = Jumps::default();
        jumps.leave(place("a", 5));
        jumps.leave(Place { path: "a".to_string(), caret: None });
        assert_eq!(jumps.behind, [place("a", 5)]);
        for caret in 0..200 {
            jumps.leave(place("a", caret));
        }
        assert_eq!((jumps.behind.len(), jumps.behind.last()), (KEPT, Some(&place("a", 199))));
    }
}
