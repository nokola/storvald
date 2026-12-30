//! A program Storvald needs and can't find on the PC (`storvald::needed`): the
//! page that needs it says so, and has a way to get it.

use crate::place;

use place::*;
use storvald::home_page::HomePage;
use storvald::needed::Needed;
use storvald::settings::UpdatesFrom;
use storvald::settings_page::SettingsPage;
use storvald::ui::{NeededLineNames, home_page, settings_page};
use storvald::AppState;
use turbodot::gogo::PointEpx;
use turbodot::{PlatformAsk, Program};

const HOME: home_page::Names = home_page::NAMES;
const SETTINGS: settings_page::Names = settings_page::NAMES;

/// What `line` of the page under the tabs says, and the button beside it.
/// `None`: it does not show.
fn said(program: &Program<AppState>, line: NeededLineNames) -> Option<(String, String)> {
    said_in(content(program), line)
}

/// What the line `line` of the page `ui` says, and what its button says,
/// while it shows.
fn said_in(ui: &turbodot::prelude::PageUi, line: NeededLineNames) -> Option<(String, String)> {
    let words = |node| ui.text_of(node).unwrap_or_default().to_string();
    (ui.layout().expect("laid out").rect(line.root).h > turbodot::prelude::Epx::ZERO).then(|| (words(line.says), words(line.get)))
}

/// `said` for the line in the tree of the project under the tabs.
fn said_in_tree(program: &Program<AppState>) -> Option<(String, String)> {
    said_in(tree_ui(program), TREE.needed)
}

fn missing(what: &str, get: &str) -> Option<(String, String)> {
    Some((what.to_string(), get.to_string()))
}

/// Presses `button` of the page under the tabs.
///
/// Returns the address that opened, when one did.
fn press(program: &mut Program<AppState>, button: turbodot::gogo::NodeId) -> Option<String> {
    let at: PointEpx = rect(program, button).center();
    press_at(program, at)
}

/// `press` for a place in the window.
fn press_at(program: &mut Program<AppState>, at: PointEpx) -> Option<String> {
    tap_at(program, at);
    std::iter::from_fn(|| program.take_platform_ask()).find_map(|ask| if let PlatformAsk::OpenUrl { url } = ask { Some(url) } else { None })
}

/// Home says that Git is missing, once a look found out: the button opens its
/// page, "Check again" says so when it is missing still, and the line is gone
/// once Git is there.
///
/// Red when the person hears of it only from what fails, or when a second look
/// changes nothing they see.
#[test]
fn home_says_that_git_is_missing() {
    let place: Place = Place::new("needs_git", &[]);
    std::fs::write(place.data.join("tabs.json"), r#"{"picked":null,"projects":[]}"#).expect("the file can be written");
    place.programs.missing.lock().unwrap().push(Needed::Git);
    let mut program: Program<AppState> = place.window();
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    assert_eq!(said(&program, HOME.needed), None, "before the first look");
    let settings_button = rect(&program, HOME.settings);
    program.app_mut().look_for_needed(false);
    until(&mut program, |program| said(program, HOME.needed).is_some());
    assert_eq!(said(&program, HOME.needed), missing("Storvald needs Git.", "Get Git"));
    assert_eq!(rect(&program, HOME.settings), settings_button, "no button moves as it comes");
    assert_eq!(press(&mut program, HOME.needed.get).as_deref(), Some("https://git-scm.com/downloads"));

    press(&mut program, HOME.needed.check);
    until(&mut program, |program| said(program, HOME.needed) == missing("Storvald still can't find Git.", "Get Git"));
    place.programs.missing.lock().unwrap().clear();
    press(&mut program, HOME.needed.check);
    until(&mut program, |program| said(program, HOME.needed).is_none());
}

/// Red when a look that began before the person asked and ends after takes back
/// what they were told.
#[test]
fn the_last_look_counts() {
    let place: Place = Place::new("needs_last_look", &["main.rs"]);
    place.programs.missing.lock().unwrap().push(Needed::Git);
    let mut program: Program<AppState> = place.start();
    let (earlier, waits) = std::sync::mpsc::channel::<()>();
    *place.programs.next_look_waits.lock().unwrap() = Some(waits);
    program.app_mut().look_for_needed(false);
    until(&mut program, |_| place.programs.next_look_waits.lock().unwrap().is_none());
    program.app_mut().look_for_needed(true);
    let still: Option<(String, String)> = missing("Storvald still can't find Git.", "Get Git");
    until(&mut program, |program| said_in_tree(program) == still);
    drop(earlier);
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        frame(&mut program);
    }
    assert_eq!(said_in_tree(&program), still);
}

/// A project says one thing at a time: Git, without which nothing works, then
/// Claude Code. A page that did not show at the look says it when it shows.
#[test]
fn a_project_says_what_its_sessions_need() {
    let place: Place = Place::new("needs_claude", &["main.rs"]);
    place.programs.missing.lock().unwrap().extend([Needed::ClaudeCode, Needed::Git, Needed::Rust]);
    let mut program: Program<AppState> = place.start();
    program.app_mut().look_for_needed(false);
    until(&mut program, |program| said_in_tree(program).is_some());
    assert_eq!(said_in_tree(&program), missing("Storvald needs Git.", "Get Git"));
    place.programs.missing.lock().unwrap().retain(|needed| *needed != Needed::Git);
    // The answer comes while Home shows.
    let home: PointEpx = program.ui().layout().expect("laid out").rect(home_tab(&program)).center();
    tap_at(&mut program, home);
    program.app_mut().look_for_needed(false);
    until(&mut program, |program| !program.app().missing.git);
    assert_eq!(said(&program, HOME.needed), None, "Home needs no more than Git");
    program.key(turbodot::gogo::Key::Tab, turbodot::gogo::Mods::CTRL);
    frame(&mut program);
    assert_eq!(said_in_tree(&program), missing("Sessions need Claude Code.", "Get Claude Code"), "Rust is for Storvald's own sources");
    let get: PointEpx = tree_rect(&program, TREE.needed.get).center();
    assert_eq!(press_at(&mut program, get).as_deref(), Some("https://claude.com/product/claude-code"));
}

/// Settings says that a local build needs Rust, while "Local build" is picked.
#[test]
fn settings_says_that_local_build_needs_rust() {
    let place: Place = Place::new("needs_rust", &["main.rs"]);
    place.programs.missing.lock().unwrap().push(Needed::Rust);
    let mut program: Program<AppState> = place.start();
    program.app_mut().set_updates_from(UpdatesFrom::LocalBuild).expect("the settings can be written");
    assert!(program.with_child_page(shown_box(&program), |_: &mut storvald::project_page::ProjectPage, host| host.nav.go(SettingsPage::default())));
    frame(&mut program);
    program.app_mut().look_for_needed(false);
    until(&mut program, |program| said(program, SETTINGS.needed).is_some());
    assert_eq!(said(&program, SETTINGS.needed), missing("A local build of Storvald needs Rust.", "Get Rust"));
    while program.is_page_arriving_or_leaving() {
        frame(&mut program);
    }
    assert_eq!(press(&mut program, SETTINGS.needed.get).as_deref(), Some("https://rustup.rs"));
    program.app_mut().set_updates_from(UpdatesFrom::Off).expect("the settings can be written");
    // Settings opened again.
    assert!(program.back());
    assert!(program.with_child_page(shown_box(&program), |_: &mut storvald::project_page::ProjectPage, host| host.nav.go(SettingsPage::default())));
    frame(&mut program);
    assert_eq!(said(&program, SETTINGS.needed), None);
}
