//! How Storvald looks as the person picks it in Settings: the background behind
//! text, and the edge of a picked tab.

use crate::place;

use std::path::Path;

use crate::guests::{open_and_keep, pane_of};
use place::{PROJECT, Place, content, frames, project_tab, rect, shown_box, start_session_by, tap_at, until};
use storvald::settings::{Background, TabStyle};
use storvald::settings_page::{SETTINGS_WINDOW, SettingsPage};
use storvald::shell_page::ShellPage;
use storvald::side_rows::RowKey;
use storvald::ui::{settings_page, settings_window_page};
use storvald::AppState;
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, NodeId, NodeName, PointEpx, PropKey, Value};
use turbodot::prelude::{Epx, PageUi};
use turbodot::{Program, WindowId};

const SETTINGS: settings_page::Names = settings_page::NAMES;

/// Picks `choice` in the list `list` of the Settings window.
fn pick(program: &mut Program<AppState>, list: NodeId, choice: NodeId) {
    if program.window_named(&SETTINGS_WINDOW).is_none() {
        assert!(program.with_page(|_: &mut ShellPage, host| SettingsPage::show_in_window(host)));
        frames(program);
    }
    let settings: WindowId = program.window_named(&SETTINGS_WINDOW).expect("Settings is open");
    program.in_window(settings, |program| {
        frames(program);
        for node in [list, choice] {
            let page: &PageUi = program.child_page_ui(settings_window_page::NAMES.content).expect("the settings");
            let at: PointEpx = page.layout().expect("laid out").rect(node).center();
            tap_at(program, at);
            frames(program);
        }
    });
    frames(program);
}

/// The page of the open file at `path`.
fn file_ui<'a>(program: &'a Program<AppState>, path: &str) -> &'a PageUi {
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane_of(program, path)).content]).expect("its page")
}

/// The background the page `ui` paints behind all it shows.
fn background(ui: &PageUi) -> Option<Value> {
    ui.runtime.resolved().prop(&ui.page, NodeId::from_index(0), PropKey::Background)
}

/// How high the line along the upper edge of the tab `tab` of `ui` is, whole:
/// the projects' tabs show a little larger than their file writes them.
fn edge_height(ui: &PageUi, tab: NodeId) -> f32 {
    let is_edge = |node: &NodeId| ui.page.str(ui.page.nodes[node.index()].name).ends_with("pickedEdge");
    let edge: NodeId = ui.page.descendants(tab).find(is_edge).expect("each tab has the line");
    ui.layout().expect("laid out").rect(edge).h.0.round()
}

/// The heights of that line on the picked tab of the project, and on the tabs
/// of its files `a.txt` and `b.txt`.
fn edges(program: &Program<AppState>) -> [f32; 3] {
    let files: &PageUi = content(program);
    let tab_of = |path: &str| -> NodeId {
        let pane: NodeId = pane_of(program, path);
        let strip: NodeId = files.strip_of_pane(pane).expect("its strip");
        files.runtime.tab_rows(&files.page, strip).into_iter().find(|tab| files.page.nodes[tab.index()].parent == pane).expect("its tab")
    };
    [edge_height(program.ui(), project_tab(program, 0)), edge_height(files, tab_of("a.txt")), edge_height(files, tab_of("b.txt"))]
}

/// A pick in Settings shows at once in the window behind it, and at the next
/// start: a darker background behind every page, and the other edge on the
/// picked tab, of projects and of files each for itself.
///
/// Red when a pick shows only after a restart, turns the other kind of tabs too,
/// or is forgotten.
#[test]
fn the_background_and_the_tabs_are_picked_in_settings() {
    let place: Place = Place::new("look", &["a.txt", "b.txt"]);
    let mut program: Program<AppState> = place.start_and_look();
    open_and_keep(&mut program, "a.txt");
    open_and_keep(&mut program, "b.txt");
    let color = |hex: u32| Some(Value::VColor(Color_Straight_Srgb_4xU8_RGBA([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0xFF])));
    let backgrounds = |program: &Program<AppState>| [background(content(program)), background(file_ui(program, "b.txt"))];
    assert_eq!((backgrounds(&program), edges(&program)), ([color(0x26282E), color(0x26282E)], [1.0, 0.0, 2.0]));

    pick(&mut program, SETTINGS.background.node(), SETTINGS.darker);
    assert_eq!((backgrounds(&program), edges(&program)), ([color(0x17181C), color(0x17181C)], [1.0, 0.0, 2.0]));
    pick(&mut program, SETTINGS.project_tabs.node(), SETTINGS.project_tabs_accent);
    assert_eq!(edges(&program), [2.0, 0.0, 2.0]);
    pick(&mut program, SETTINGS.file_tabs.node(), SETTINGS.file_tabs_light);
    assert_eq!(edges(&program), [2.0, 0.0, 1.0]);
    program.quitting();
    drop(program);

    let mut again: Program<AppState> = place.start();
    frames(&mut again);
    let settings = &again.app().settings;
    assert_eq!((settings.background, settings.project_tabs, settings.file_tabs), (Background::Darker, TabStyle::Accent, TabStyle::Light));
    assert_eq!((backgrounds(&again), edges(&again)), ([color(0x17181C), color(0x17181C)], [2.0, 0.0, 1.0]));
    pick(&mut again, SETTINGS.background.node(), SETTINGS.dark_gray);
    pick(&mut again, SETTINGS.project_tabs.node(), SETTINGS.project_tabs_light);
    pick(&mut again, SETTINGS.file_tabs.node(), SETTINGS.file_tabs_accent);
    assert_eq!((backgrounds(&again), edges(&again)), ([color(0x26282E), color(0x26282E)], [1.0, 0.0, 2.0]));
}

/// The switch "Folder names in tabs" shows them at once, and takes them away at
/// once, in the project that is open behind Settings.
///
/// Red when the tabs change only once another project was picked.
#[test]
fn folder_names_show_as_the_switch_turns() {
    let place: Place = Place::new("look_folders", &["a.txt"]);
    std::fs::create_dir_all(place.folder.join("docs")).expect("a folder can be made");
    std::fs::write(place.folder.join("docs/plan.txt"), "text").expect("a file can be written");
    let mut program: Program<AppState> = place.start_and_look();
    open_and_keep(&mut program, "docs/plan.txt");
    let says_folder = |program: &Program<AppState>| {
        let ui: &PageUi = content(program);
        ui.page.descendants(pane_of(program, "docs/plan.txt")).any(|node| ui.text_of(node) == Some("docs") && rect(program, node).w > Epx::ZERO)
    };
    assert!(!says_folder(&program));
    for is_on in [true, false] {
        pick(&mut program, SETTINGS.folder_names.root, SETTINGS.folder_names_title);
        assert_eq!((program.app().settings.shows_folder_names_in_tabs, says_folder(&program)), (is_on, is_on));
    }
}

/// Both backgrounds with both kinds of tabs, for a look by eye:
/// `target/pictures/look_*.png`. A picked tab ends in its page's color.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_looks_are_drawn() {
    let place: Place = Place::new("look_drawn", &["a.txt", "b.txt"]);
    std::fs::write(place.folder.join("main.rs"), "/// Lands on the moon.\nfn main() {\n    let fuel: f32 = 3.0; // seconds\n    println!(\"{fuel} left\");\n}\n").expect("the file can be written");
    let mut program: Program<AppState> = place.start_and_look();
    start_session_by(&mut program, &RowKey::NewSession);
    until(&mut program, |program| program.app().chats.iter().all(|chat| chat.is_running()));
    open_and_keep(&mut program, "main.rs");
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let pictures: &Path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    for (name, background, project_tabs, file_tabs, behind) in [("gray", Background::DarkGray, TabStyle::Light, TabStyle::Accent, [0x26, 0x28, 0x2E, 0xFF]), ("darker", Background::Darker, TabStyle::Accent, TabStyle::Light, [0x17, 0x18, 0x1C, 0xFF])] {
        assert!(program.with_page(|_: &mut ShellPage, host| {
            host.app.set_look(|settings| (settings.background, settings.project_tabs, settings.file_tabs) = (background, project_tabs, file_tabs)).expect("the settings can be written");
            ShellPage::show_look(host);
            host.with_every_page(|project: &mut storvald::project_page::ProjectPage, host| project.show_tab_style(host));
        }));
        frames(&mut program);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the window is drawn");
        picture.save_png(&pictures.join(format!("look_{name}.png"))).expect("the picture is saved");
        // The foot of the picked project's tab, at its left end too, which is a
        // picture of its own.
        let tab = program.ui().layout().expect("laid out").rect(project_tab(&program, 0));
        for x in [tab.center().x, tab.x + Epx(15.0)] {
            let foot: [u8; 4] = picture.at(x.0 as u32, tab.bottom().0.round() as u32 - 1);
            // One step off: the sheet's color runs to the page's in the middle of
            // the last row.
            assert!(foot.iter().zip(behind).all(|(foot, behind)| foot.abs_diff(behind) <= 1), "{name}, at {x:?}: {foot:?}, not {behind:?}");
        }
    }
}
