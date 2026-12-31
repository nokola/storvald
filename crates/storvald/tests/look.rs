//! How Storvald looks as the person picks it in Settings: the background behind
//! text, the accent color, and the edge of a picked tab.

use crate::place;

use std::path::Path;

use crate::guests::{open_and_keep, pane_of};
use place::{PROJECT, Place, content, frames, project_tab, rect, shown_box, start_session_by, tap_at, until};
use storvald::settings::{Accent, Background, TabStyle};
use storvald::settings_page::{SETTINGS_WINDOW, SettingsPage};
use storvald::shell_page::ShellPage;
use storvald::side_rows::RowKey;
use storvald::ui::{file_page, preview_page, settings_page, settings_window_page};
use storvald::AppState;
use turbodot::gogo::draw::area_px_box;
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

/// The colors of the discs of "Accent color", as the Settings window shows them.
fn discs(program: &mut Program<AppState>) -> Vec<Color_Straight_Srgb_4xU8_RGBA> {
    let settings: WindowId = program.window_named(&SETTINGS_WINDOW).expect("Settings is open");
    let mut colors: Vec<Color_Straight_Srgb_4xU8_RGBA> = Vec::new();
    program.in_window(settings, |program| {
        let ui: &PageUi = program.child_page_ui(settings_window_page::NAMES.content).expect("the settings");
        let is_disc = |node: &NodeId| ui.page.str(ui.page.nodes[node.index()].name).ends_with("disc");
        colors = ui.page.descendants(NodeId::from_index(0)).filter(is_disc).map(|disc| color_of(ui, disc, PropKey::Color)).collect();
    });
    colors
}

fn color_of(ui: &PageUi, node: NodeId, key: PropKey) -> Color_Straight_Srgb_4xU8_RGBA {
    match ui.runtime.resolved().prop(&ui.page, node, key) {
        Some(Value::VColor(color)) => color,
        other => panic!("no color, but {other:?}"),
    }
}

/// How bright `color` is to the eye, 0 for black and 1 for white (WCAG's
/// "relative luminance").
fn brightness(color: Color_Straight_Srgb_4xU8_RGBA) -> f32 {
    let linear = |part: u8| {
        let part: f32 = f32::from(part) / 255.0;
        if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(color.0[0]) + 0.7152 * linear(color.0[1]) + 0.0722 * linear(color.0[2])
}

/// A press on a disc of "Accent color" colors every window at once with that
/// disc's color, and the next start has it. Blue is the color Storvald's pages
/// are written in. A page of the person's own, in its preview, keeps the accent
/// its file says.
///
/// Red when a pick shows only after a restart, a disc shows another color than
/// it gives, or the preview shows the person's page in Storvald's color.
#[test]
fn the_accent_color_is_picked_in_settings() {
    let place: Place = Place::new("look_accent", &["a.txt"]);
    std::fs::write(place.folder.join("menu.gogo"), "theme { accent = #102030 }\nView menu background=accent { Label hello text=\"Hello\" }\n").expect("a file can be written");
    let mut program: Program<AppState> = place.start_and_look();
    open_and_keep(&mut program, "a.txt");
    // The line along the picked tab of a file, in the accent color.
    let edge = |program: &Program<AppState>| {
        let ui: &PageUi = content(program);
        let edge: NodeId = ui.page.descendants(pane_of(program, "a.txt")).find(|node| ui.page.str(ui.page.nodes[node.index()].name).ends_with("pickedEdge")).expect("each tab has the line");
        color_of(ui, edge, PropKey::Color)
    };
    let picks: [(NodeId, Accent); 8] = [(SETTINGS.purple, Accent::Purple), (SETTINGS.pink, Accent::Pink), (SETTINGS.red, Accent::Red), (SETTINGS.orange, Accent::Orange), (SETTINGS.green, Accent::Green), (SETTINGS.teal, Accent::Teal), (SETTINGS.gray, Accent::Gray), (SETTINGS.blue, Accent::Blue)];
    let first: Color_Straight_Srgb_4xU8_RGBA = edge(&program);
    let mut shown: Vec<Color_Straight_Srgb_4xU8_RGBA> = Vec::new();
    for (disc, accent) in picks {
        pick(&mut program, disc, disc);
        assert_eq!(program.app().settings.accent, accent);
        shown.push(edge(&program));
    }
    assert_eq!(shown[7], first, "Blue is the one a first start has");
    shown.rotate_right(1);
    assert_eq!(shown, discs(&mut program), "each disc has the color it gives");
    // White words on a button of it, and a link of it over the lighter background.
    for color in &shown {
        let (on_it, on_page): (f32, f32) = (1.05 / (brightness(*color) + 0.05), (brightness(*color) + 0.05) / (brightness(Color_Straight_Srgb_4xU8_RGBA([0x26, 0x28, 0x2E, 0xFF])) + 0.05));
        assert!(on_it >= 3.0 && on_page >= 4.5, "{color:?} is hard to read: {on_it} under white, {on_page} on the page");
    }

    pick(&mut program, SETTINGS.pink, SETTINGS.pink);
    open_and_keep(&mut program, "menu.gogo");
    let own = |program: &Program<AppState>| {
        let pane: NodeId = PROJECT.open_files.at(pane_of(program, "menu.gogo")).content;
        let ui: &PageUi = program.child_page_ui_in(&[shown_box(program), pane, file_page::NAMES.preview.node(), preview_page::NAMES.page.node()])?;
        Some(color_of(ui, NodeId::from_index(0), PropKey::Background))
    };
    until(&mut program, |program| own(program).is_some());
    let its_file_says: Option<Color_Straight_Srgb_4xU8_RGBA> = Some(Color_Straight_Srgb_4xU8_RGBA([0x10, 0x20, 0x30, 0xFF]));
    assert_eq!(own(&program), its_file_says);
    pick(&mut program, SETTINGS.green, SETTINGS.green);
    assert_eq!(own(&program), its_file_says, "after another pick too");
    program.quitting();
    drop(program);

    let mut again: Program<AppState> = place.start();
    frames(&mut again);
    assert_eq!((again.app().settings.accent, again.accent()), (Accent::Green, Some(shown[5])));
}

/// Each disc of "Accent color" is in the middle of its ring to the pixel, on a
/// screen of each scaling Windows offers.
///
/// Red when the disc is a smaller box in the middle: at 150 % one of 20 in a ring
/// of 30 has 5 pixels on one side and 4 on the other.
#[test]
fn each_accent_disc_is_in_the_middle_of_its_ring() {
    let place: Place = Place::new("look_discs", &["a.txt"]);
    let mut program: Program<AppState> = place.start_and_look();
    assert!(program.with_page(|_: &mut ShellPage, host| SettingsPage::show_in_window(host)));
    frames(&mut program);
    let settings: WindowId = program.window_named(&SETTINGS_WINDOW).expect("Settings is open");
    program.in_window(settings, |program| {
        frames(program);
        let ui: &PageUi = program.child_page_ui(settings_window_page::NAMES.content).expect("the settings");
        let named = |end: &str| -> Vec<NodeId> { ui.page.descendants(NodeId::from_index(0)).filter(|node| ui.page.str(ui.page.nodes[node.index()].name).ends_with(end)).collect() };
        let (rings, discs): (Vec<NodeId>, Vec<NodeId>) = (named("/ring"), named("/disc"));
        assert_eq!((rings.len(), discs.len()), (8, 8));
        for scale in [1.0, 1.25, 1.5, 1.6, 1.75, 2.0, 2.25, 2.5, 3.0, 3.5] {
            for (ring, disc) in rings.iter().zip(&discs) {
                let in_pixels = |node: NodeId| area_px_box(&ui.layout().expect("laid out").rect(node), scale);
                let (ring, disc): ([f32; 4], [f32; 4]) = (in_pixels(*ring), in_pixels(*disc));
                for side in 0..2 {
                    let (before, after): (f32, f32) = (disc[side] - ring[side], ring[side] + ring[side + 2] - disc[side] - disc[side + 2]);
                    assert_eq!(before, after, "at {scale}: the disc {disc:?} in the ring {ring:?}");
                }
            }
        }
    });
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

/// Both backgrounds with both kinds of tabs, each in another accent, and Settings,
/// for a look by eye:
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
    for (name, background, accent, project_tabs, file_tabs, behind) in [("gray", Background::DarkGray, Accent::Blue, TabStyle::Light, TabStyle::Accent, [0x26, 0x28, 0x2E, 0xFF]), ("darker", Background::Darker, Accent::Purple, TabStyle::Accent, TabStyle::Light, [0x17, 0x18, 0x1C, 0xFF])] {
        assert!(program.with_page(|_: &mut ShellPage, host| {
            host.app.set_look(|settings| (settings.background, settings.accent, settings.project_tabs, settings.file_tabs) = (background, accent, project_tabs, file_tabs)).expect("the settings can be written");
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
    // Settings, in the accent picked last.
    pick(&mut program, SETTINGS.purple, SETTINGS.purple);
    let settings: WindowId = program.window_named(&SETTINGS_WINDOW).expect("Settings is open");
    program.in_window(settings, |program| {
        let picture: turbodot::Picture = gpu.draw_program(program).expect("the window is drawn");
        picture.save_png(&pictures.join("look_settings.png")).expect("the picture is saved");
        // The picked swatch on a screen of 150 %: from its middle to each side, as
        // many pixels of the disc, then of the page, then of the ring.
        program.set_px_per_epx(turbodot::prelude::PxPerEpx(1.5));
        frames(program);
        let picture: turbodot::Picture = gpu.draw_program(program).expect("the window is drawn");
        picture.save_png(&pictures.join("look_settings_150.png")).expect("the picture is saved");
        let ui: &PageUi = program.child_page_ui(settings_window_page::NAMES.content).expect("the settings");
        let (page, swatch) = (program.ui().layout().expect("laid out").rect(settings_window_page::NAMES.content), ui.layout().expect("laid out").rect(SETTINGS.purple));
        let [x, y, w, h]: [f32; 4] = area_px_box(&turbodot::gogo::RectEpx { x: swatch.x + page.x, y: swatch.y + page.y, ..swatch }, 1.5);
        let is_like = |at: (f32, f32), color: [u8; 4]| picture.at(at.0 as u32, at.1 as u32).iter().zip(color).all(|(is, of)| is.abs_diff(of) < 40);
        let count = |points: Vec<(f32, f32)>, color: [u8; 4]| points.into_iter().filter(|at| is_like(*at, color)).count();
        let across = |from: f32, to: f32| -> Vec<(f32, f32)> { (from as u32..to as u32).map(|x| (x as f32, y + (h / 2.0).floor())).collect() };
        let down = |from: f32, to: f32| -> Vec<(f32, f32)> { (from as u32..to as u32).map(|y| (x + (w / 2.0).floor(), y as f32)).collect() };
        let behind: [u8; 4] = [0x17, 0x18, 0x1C, 0xFF];
        // Half of an odd width is its middle pixel's; that one is left out.
        let (half_w, half_h): (f32, f32) = ((w / 2.0).floor(), (h / 2.0).floor());
        let rooms: [usize; 4] = [across(x, x + half_w), across(x + w - half_w, x + w), down(y, y + half_h), down(y + h - half_h, y + h)].map(|points| count(points, behind));
        assert!(rooms[0] == rooms[1] && rooms[2] == rooms[3] && rooms[0] >= 3, "pixels between the disc and the ring, left, right, above, below: {rooms:?}");
    });
}
