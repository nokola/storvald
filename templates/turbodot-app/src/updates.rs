//! New versions of the program: where they come from, and the line that offers
//! one (`ui/update_line.gogo`).

use turbodot::Release;
use turbodot::prelude::*;

use crate::AppState;
use crate::ui::UpdateLineNames;

/// Where the releases are, and the public half of the key they are signed
/// with. `None` until the first release: the program looks nowhere.
///
/// "How do I make a release?" in TurboDot's `docs/COOKBOOK.md` gets both.
const RELEASES: Option<(&str, [u8; 32])> = None;

/// For `StartOptions::updates_from`. A build with no number, such as
/// `cargo run`, takes no update.
pub fn release() -> Option<Release> {
    let (address, public_key) = RELEASES?;
    Release::of_build(option_env!("MY_PROJECT_BUILD"), address, public_key)
}

/// Shows `line` while a new version waits, or while one could not be put in
/// place. For a page's `frame`.
pub fn show(host: &mut Host<AppState>, line: UpdateLineNames) {
    let ready = host.updates.ready();
    let problem = host.updates.problem();
    host.ui.set_visible(line.root, ready.is_some() || problem.is_some());
    host.ui.set_text(line.says, problem.unwrap_or("A new version is ready"));
    host.ui.set_visible(line.update, ready.is_some());
    host.ui.set_visible(line.what_changed, ready.is_some_and(|new| new.changes.is_some()));
}

/// Shows what changed in the version that waits, or hides it.
pub fn show_changes(host: &mut Host<AppState>, line: UpdateLineNames, is_open: bool) {
    let changes = host.updates.ready().and_then(|new| new.changes.as_deref()).unwrap_or_default();
    host.ui.set_markdown(line.changes, changes);
    host.ui.set_visible(line.changes, is_open);
}
