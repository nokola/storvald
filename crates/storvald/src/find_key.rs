//! Ctrl+F looks wider with each press: first in the chat or the file the person
//! is in, by its find bar, then in all files of the project, from the box over
//! the tree (`project_page/find_all.rs`). Ctrl+Shift+F goes to that box at once.

use turbodot::gogo::{Key, Mods};
use turbodot::prelude::*;
use turbodot::FindBar;

use crate::AppState;
use crate::project_page::ProjectPage;

/// What a find bar's button for more says: where a second Ctrl+F leads.
const ALL_FILES: &str = "All files  Ctrl+F";

/// The least width of a pane whose find bar has that button.
///
/// Needed because the bar's field and its other buttons are 430 wide: in a
/// narrower pane one more pushes the cross out of view.
const WIDTH_WITH_ALL_FILES: Epx = Epx(580.0);

/// What a key asks to find in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FindKey {
    /// Ctrl+F: what the person has before them.
    Here,
    /// Ctrl+Shift+F.
    InAllFiles,
}

impl FindKey {
    /// What `key` asks, pressed with `mods` held. `None`: nothing of the kind.
    ///
    /// Needed in one place because each page that hears every key hands these
    /// on: a terminal, and the program that runs live.
    pub fn of(key: Key, mods: Mods) -> Option<FindKey> {
        let is_f: bool = matches!(key, Key::Char('f' | 'F')) && mods.ctrl && !mods.alt;
        is_f.then_some(if mods.shift { FindKey::InAllFiles } else { FindKey::Here })
    }
}

/// Goes from the page of a chat or a file to the box that finds in all files,
/// when `key` asks for it: Ctrl+F while the person is in `find`, its find bar over
/// `doc`, or Ctrl+Shift+F. The words go along: those in the field, else those
/// selected in `doc`.
///
/// Returns whether it did.
pub(crate) fn go_on_in_all_files(host: &mut Host<AppState>, find: &FindBar, doc: NodeId, key: Key, mods: Mods) -> bool {
    let is_asked: bool = match FindKey::of(key, mods) {
        Some(FindKey::Here) => find.has_keyboard(host),
        Some(FindKey::InAllFiles) => true,
        None => false,
    };
    is_asked && find_in_all_files(host, &find.words_in_use(host, doc))
}

/// Asks the project's page that holds this one for the box, with `words` in it.
///
/// Returns false for a page that no project's page holds.
pub(crate) fn find_in_all_files(host: &mut Host<AppState>, words: &str) -> bool {
    host.with_parent_page(|project: &mut ProjectPage, host| project.find_in_all_files(host, words))
}

/// Shows the button for all files in `find`, the find bar over `doc`, where the
/// pane has room for it. Call it as the bar opens, and after each layout: the
/// person makes panes narrower.
pub(crate) fn offer_all_files(host: &mut Host<AppState>, find: &FindBar, doc: NodeId) {
    if find.is_open() {
        let has_room: bool = host.ui.layout().is_some_and(|layout| layout.rect(doc).w >= WIDTH_WITH_ALL_FILES);
        find.say_more(host, if has_room { ALL_FILES } else { "" });
    }
}
