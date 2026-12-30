//! Rules and skills Storvald took from GitHub while it ran
//! (docs/todo-updates.md/UP7): a row says what changed, and "Take the version
//! before" goes back. A test program of its own: the set in use is the
//! program's (`system_set::SETS`).

mod place;

use std::collections::BTreeMap;

use place::*;
use storvald::AppState;
use storvald::side_rows::{List, RowKey};
use storvald::system_set::{CARRIED_VERSION, Published, RULES, SETS, SKILLS, Sets, UPDATES_PATH};
use storvald::ui::file_page;
use turbodot::Program;
use turbodot::gogo::{NodeId, NodeName, RectEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};

/// Nodes of an open file's page.
const FILE: file_page::Names = file_page::NAMES;

/// The page of the open file at `path`.
fn file_ui<'a>(program: &'a Program<AppState>, path: &str) -> &'a PageUi {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("the file has a pane");
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content]).expect("its page")
}

fn place_of(program: &Program<AppState>, path: &str, node: impl NodeName) -> RectEpx {
    file_ui(program, path).layout().expect("laid out").rect(node)
}

/// Whether the side pane has a row that says `title`.
fn has_row(program: &Program<AppState>, title: &str) -> bool {
    page(program).side_rows().iter().any(|row| row.title == title)
}

/// A set taken at a start before shows as a row over every project's rules
/// and skills; its page shows the lines that changed. "Take the version
/// before" goes back to the rules Storvald came with, writes them where
/// Claude Code reads them, and that set never comes back.
///
/// Red when the row does not come, the page does not show the changed lines,
/// or the set taken back is in use at the next start.
#[test]
fn rules_taken_from_github_say_what_changed_and_can_be_taken_back() {
    let place: Place = Place::new("set_update", &["main.rs"]);
    let map = |part: &[(&str, &str)]| -> BTreeMap<String, String> { part.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect() };
    let mut set: Published = Published { version: CARRIED_VERSION + 10, rules: map(RULES), skills: map(SKILLS) };
    let ui_text: String = set.rules["ui-text.md"].replace("Active voice, one person", "Use the active voice, one person");
    set.rules.insert("ui-text.md".to_string(), ui_text);
    assert_eq!(Sets::new().take(&place.data, set), Ok(true));
    SETS.read_kept(&place.data);
    let written: std::path::PathBuf = place.claude.join("rules/storvald/ui-text.md");
    std::fs::create_dir_all(written.parent().expect("a folder")).expect("the folder can be made");

    let mut program: Program<AppState> = place.start();
    // Closed, so the rows below stay in view.
    for list in [List::WorkingOn, List::Terminals] {
        tap(&mut program, &RowKey::List(list));
    }
    tap(&mut program, &RowKey::List(List::SkillsAndRules));
    assert!(has_row(&program, "1 rule updated"));
    tap(&mut program, &RowKey::AiFile(UPDATES_PATH.to_string()));
    until(&mut program, |program| content(program).row_for_key(PROJECT.panes, &ItemKey::from(UPDATES_PATH)).is_some());
    until(&mut program, |program| place_of(program, UPDATES_PATH, FILE.markdown).h > Epx::ZERO);
    let shown: String = file_ui(&program, UPDATES_PATH).source_of(FILE.markdown).unwrap_or_default().to_string();
    for part in ["# 1 rule updated\n", "\n## Rule `ui-text.md`\n", "\n- Active voice, one person to another.", "\n+ Use the active voice, one person to another."] {
        assert!(shown.contains(part), "{part:?} in {shown}");
    }

    let rect: RectEpx = place_of(&program, UPDATES_PATH, FILE.take_before);
    assert!(rect.h > Epx::ZERO, "Take the version before shows");
    tap_at(&mut program, rect.center());
    assert_eq!(SETS.version(), CARRIED_VERSION);
    until(&mut program, |program| !has_row(program, "1 rule updated") && place_of(program, UPDATES_PATH, FILE.take_before).h == Epx::ZERO);
    let carried: &str = RULES.iter().find(|(name, _)| *name == "ui-text.md").expect("carried").1;
    assert_eq!(std::fs::read_to_string(&written).ok().as_deref(), Some(carried), "written where Claude Code reads it");
    let next_start: Sets = Sets::new();
    next_start.read_kept(&place.data);
    assert_eq!(next_start.version(), CARRIED_VERSION);
}
