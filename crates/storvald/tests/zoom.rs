//! Ctrl and the wheel over each part of Storvald, and the "Zoom" part of
//! Settings, with no window (docs/todo-zoom.md).

use crate::place;

use place::*;
use storvald::settings_page::SettingsPage;
use storvald::side_rows::RowKey;
use storvald::ui::{file_page, settings_page};
use storvald::zoom_parts;
use turbodot::{WheelStep, ZoomLevels, ZoomPart};
use storvald::{AppState, WINDOW_SIZE_EPX};
use turbodot::Program;
use turbodot::gogo::{Key, Kind, Mods, NodeId, PointEpx, RectEpx, ZoomBy};
use turbodot::prelude::{Epx, ItemKey, PageUi};

const FILE: file_page::Names = file_page::NAMES;
const SETTINGS: settings_page::Names = settings_page::NAMES;

/// Frames until nothing glides.
fn rest(program: &mut Program<AppState>) {
    for _ in 0..30 {
        frame(program);
    }
}

/// The page of the open file at `path`.
fn file_ui<'a>(program: &'a Program<AppState>, path: &str) -> &'a PageUi {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("it is open");
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content]).expect("its page")
}

/// The zoom `node` of the page `ui` shows at.
fn zoom_of(ui: &PageUi, node: NodeId) -> f32 {
    ui.runtime.resolved().zoom_of(node)
}

/// The program in `place`, a tenth for a notch of the wheel.
fn started(place: &Place) -> Program<AppState> {
    let mut program: Program<AppState> = place.start();
    program.app_mut().set_zoom_wheel_step(WheelStep::of_percent(10)).expect("kept");
    program
}

/// Turns the wheel by `notches` with Ctrl held, over `at`.
fn zoom_at(program: &mut Program<AppState>, at: PointEpx, notches: f32) {
    assert!(program.wheel(at, notches, Mods::CTRL));
    rest(program);
}

fn shows_row(program: &Program<AppState>, name: &str) -> f32 {
    row_rect(program, &RowKey::File(name.to_string())).h.0
}

/// The strip of tabs over the open files.
fn strip(program: &Program<AppState>) -> RectEpx {
    let ui: &PageUi = content(program);
    let side: RectEpx = rect(program, PROJECT.side_pane);
    (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.page.nodes[*node].kind == Kind::Tabs).map(|node| rect(program, node)).find(|strip| strip.x > side.x && strip.w > Epx::ZERO && strip.h > Epx::ZERO).expect("the files have tabs")
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// The wheel over one text zooms every text, Markdown as it is written too,
/// and nothing else. A file opened later has that zoom, and so has the next
/// start, from its first frame on.
///
/// Red when the level is one file's, when the tree zooms with it, or when a
/// page glides to its level as it opens.
#[test]
fn a_text_zooms_with_every_other_text() {
    let place: Place = Place::new("zoom_text", &["one.rs", "two.rs"]);
    std::fs::write(place.folder.join("notes.md"), "# Notes\n\nSome words.\n").expect("the file can be written");
    let mut program: Program<AppState> = started(&place);
    tap(&mut program, &RowKey::File("one.rs".to_string()));
    until(&mut program, |program| file_ui(program, "one.rs").layout().is_some_and(|layout| layout.rect(FILE.code).h > Epx::ZERO));
    let row: f32 = shows_row(&program, "one.rs");
    let pane: RectEpx = program.ui().layout().expect("laid out").rect(shown_box(&program));
    let over_text: PointEpx = PointEpx { x: pane.right() - Epx(80.0), y: pane.bottom() - Epx(80.0) };

    zoom_at(&mut program, over_text, 2.0);
    let level: f32 = program.app().settings.zoom.of(zoom_parts::TEXT);
    assert!(close(level, 1.21), "two notches of a tenth: {level}");
    assert!(close(zoom_of(file_ui(&program, "one.rs"), FILE.code), level));
    assert_eq!(shows_row(&program, "one.rs"), row, "the tree stays");

    tap(&mut program, &RowKey::File("two.rs".to_string()));
    until(&mut program, |program| file_ui(program, "two.rs").layout().is_some_and(|layout| layout.rect(FILE.code).h > Epx::ZERO));
    assert!(close(zoom_of(file_ui(&program, "two.rs"), FILE.code), level), "opened later, with no glide");

    // Markdown as it reads has a level of its own.
    tap(&mut program, &RowKey::File("notes.md".to_string()));
    until(&mut program, |program| file_ui(program, "notes.md").layout().is_some_and(|layout| layout.rect(FILE.markdown).h > Epx::ZERO));
    zoom_at(&mut program, over_text, -1.0);
    let zoom: &ZoomLevels = &program.app().settings.zoom;
    assert!(close(zoom.of(zoom_parts::MARKDOWN_PREVIEW), 1.0 / 1.1) && close(zoom.of(zoom_parts::TEXT), level));
    assert!(close(zoom_of(file_ui(&program, "notes.md"), FILE.markdown), 1.0 / 1.1) && close(zoom_of(file_ui(&program, "notes.md"), FILE.code), level));

    // Ctrl+0 with the mouse over it, and the level is written once the wheel
    // rests.
    program.hover(over_text);
    program.key(turbodot::gogo::Key::Char('0'), Mods::CTRL);
    rest(&mut program);
    assert_eq!(program.app().settings.zoom.of(zoom_parts::MARKDOWN_PREVIEW), 1.0);
    assert!(close(storvald::settings::Settings::read(&place.data.join("settings.json")).zoom.of(zoom_parts::TEXT), level), "kept");
    let kept: String = program.app().settings.zoom.of(zoom_parts::TEXT).to_string();
    drop(program);

    let mut again: Program<AppState> = place.start();
    assert_eq!(again.app().settings.zoom.of(zoom_parts::TEXT).to_string(), kept);
    tap(&mut again, &RowKey::File("one.rs".to_string()));
    until(&mut again, |program| file_ui(program, "one.rs").layout().is_some_and(|layout| layout.rect(FILE.code).h > Epx::ZERO));
    assert!(close(zoom_of(file_ui(&again, "one.rs"), FILE.code), level));
}

/// The wheel over the side pane zooms all of it: the rows, and the project's
/// name over them. The row under the mouse stays under it.
#[test]
fn the_tree_zooms_with_the_projects_name() {
    let names: Vec<String> = (0..60).map(|at| format!("file_{at:02}.txt")).collect();
    let place: Place = Place::new("zoom_tree", &names.iter().map(String::as_str).collect::<Vec<_>>());
    let mut program: Program<AppState> = started(&place);
    let (row, name): (f32, f32) = (shows_row(&program, "file_01.txt"), tree_rect(&program, TREE.project_name).h.0);
    let tree: RectEpx = tree_rect(&program, TREE.lists);
    program.wheel(tree.center(), -8.0, Mods::NONE);
    rest(&mut program);
    let under = |program: &Program<AppState>, at: PointEpx| names.iter().find(|name| {
        let ui: &PageUi = tree_ui(program);
        ui.row_for_key(TREE.lists, &ItemKey::from(&RowKey::File(name.to_string()))).is_some_and(|row| tree_rect(program, row).contains(at))
    }).cloned();
    let before: Option<String> = under(&program, tree.center());
    assert!(before.is_some(), "a file is there");
    zoom_at(&mut program, tree.center(), 4.0);
    let level: f32 = program.app().settings.zoom.of(zoom_parts::PROJECT_TREE);
    assert_eq!(under(&program, tree.center()), before);
    let shown: String = before.expect("a file");
    assert!(close(shows_row(&program, &shown), row * level), "{} is {row} at {level}", shows_row(&program, &shown));
    assert!((tree_rect(&program, TREE.project_name).h.0 - name * level).abs() < 1.0);
}

/// The wheel over the window's tabs zooms the tabs of the files too, and the
/// other way round. Their strips are as high as they need: at 100 % that of the
/// window is 108 % of the 44 its file writes, and that of the files as written.
#[test]
fn the_tabs_of_the_window_and_of_files_zoom_together() {
    let place: Place = Place::new("zoom_tabs", &["one.rs", "two.rs"]);
    let mut program: Program<AppState> = started(&place);
    tap(&mut program, &RowKey::File("one.rs".to_string()));
    rest(&mut program);
    let bar = |program: &Program<AppState>| program.ui().layout().expect("laid out").rect(SHELL.title_bar);
    let (title_bar, files): (f32, f32) = (bar(&program).h.0, strip(&program).h.0);
    assert!((title_bar - 44.0 * 1.08).abs() < 1.0 && files == 36.0, "{title_bar}, {files}");
    let home: PointEpx = program.ui().layout().expect("laid out").rect(home_tab(&program)).center();
    zoom_at(&mut program, home, 3.0);
    let level: f32 = program.app().settings.zoom.of(zoom_parts::TABS);
    assert!(close(level, 1.331));
    assert!(close(strip(&program).h.0, files * level), "{} for {files}", strip(&program).h.0);
    assert!((bar(&program).h.0 - title_bar * level).abs() < 1.5, "{} for {title_bar}", bar(&program).h.0);

    let over_files: PointEpx = PointEpx { x: strip(&program).x + Epx(30.0), y: strip(&program).center().y };
    zoom_at(&mut program, over_files, -3.0);
    assert_eq!(program.app().settings.zoom.of(zoom_parts::TABS), 1.0);
    assert_eq!((bar(&program).h.0, strip(&program).h.0), (title_bar, files));
    // Between the tabs and the window's buttons nothing zooms.
    let local: RectEpx = program.ui().layout().expect("laid out").rect(SHELL.window_buttons.root);
    program.wheel(local.center(), 1.0, Mods::CTRL);
    assert_eq!(program.app().settings.zoom.of(zoom_parts::TABS), 1.0);
}

/// Settings says each level and steps it by tens; "Reset" brings 100% back, and
/// a click on the percent opens a field to type another. It follows a level the wheel changes meanwhile, and its
/// page scrolls: the rows are more than a small window shows.
#[test]
fn settings_sets_each_level() {
    let start = storvald::Start::default();
    let mut program: Program<AppState> = storvald::program_on(SettingsPage::default(), start).expect("the pages can be shown");
    rest(&mut program);
    let row = |program: &Program<AppState>, part: ZoomPart| -> settings_page::ZoomsSlot {
        let at: usize = zoom_parts::ALL.iter().position(|(other, _)| *other == part).expect("a part");
        SETTINGS.zooms.at(program.ui().rows(SETTINGS.zooms)[at])
    };
    let press = |program: &mut Program<AppState>, node: NodeId| {
        program.tap(node, program_clock());
        rest(program);
    };
    let percent = |program: &Program<AppState>, part: ZoomPart| program.ui().text_of(row(program, part).percent).map(str::to_string).expect("a percent");
    let titles: Vec<String> = zoom_parts::ALL.into_iter().map(|(part, _)| program.ui().text_of(row(&program, part).part_title).expect("a title").to_string()).collect();
    assert_eq!(titles, ["Text", "Project Tree", "Tabs", "UI Preview", "Markdown Preview", "Terminal", "AI Sessions"]);
    let text: settings_page::ZoomsSlot = row(&program, zoom_parts::TEXT);
    press(&mut program, text.larger);
    press(&mut program, text.larger);
    assert_eq!((percent(&program, zoom_parts::TEXT).as_str(), program.app().settings.zoom.of(zoom_parts::TEXT)), ("120%", 1.2));
    press(&mut program, text.reset);
    assert!(program.ui().runtime.disabled(&program.ui().page, text.reset), "nothing to bring back");
    press(&mut program, text.smaller);
    assert_eq!((percent(&program, zoom_parts::TEXT).as_str(), percent(&program, zoom_parts::TABS).as_str()), ("90%", "100%"));
    for _ in 0..4 {
        press(&mut program, text.smaller);
    }
    assert_eq!(percent(&program, zoom_parts::TEXT), "50%");
    press(&mut program, text.smaller);
    assert_eq!(percent(&program, zoom_parts::TEXT), "50%", "the least");
    let type_level = |program: &mut Program<AppState>, words: &str| -> (String, f32) {
        press(program, text.percent);
        for letter in words.chars() {
            program.key(Key::Char(letter), Mods::NONE);
        }
        program.key(Key::Enter, Mods::NONE);
        rest(program);
        (percent(program, zoom_parts::TEXT), program.app().settings.zoom.of(zoom_parts::TEXT))
    };
    for (words, says, level) in [("137", "137%", 1.37), ("92 %", "92%", 0.92), ("112,6%", "113%", 1.13), ("wide", "113%", 1.13), ("9999", "300%", 3.0), ("0", "50%", 0.5)] {
        assert_eq!(type_level(&mut program, words), (says.to_string(), level), "typed {words:?}");
    }
    assert_eq!(program.ui().input.focused(), Some(text.percent), "the button is back, with the keyboard");
    // Left with a press elsewhere, what was typed counts too.
    press(&mut program, text.percent);
    program.key(Key::Char('7'), Mods::NONE);
    program.key(Key::Char('5'), Mods::NONE);
    let of_tabs: NodeId = row(&program, zoom_parts::TABS).percent;
    press(&mut program, of_tabs);
    assert_eq!((percent(&program, zoom_parts::TEXT).as_str(), program.app().settings.zoom.of(zoom_parts::TEXT)), ("75%", 0.75));
    program.key(Key::Enter, Mods::NONE);
    press(&mut program, text.reset);
    program.app_mut().set_zoom(zoom_parts::TABS, 1.331);
    rest(&mut program);
    assert_eq!(percent(&program, zoom_parts::TABS), "133%");
    let about = |program: &Program<AppState>| program.ui().layout().expect("laid out").rect(SETTINGS.about_button).bottom();
    // A window too low for the page by a third of its height shows a part.
    let low: Epx = about(&program);
    let view: Epx = Epx((low.0 * 2.0 / 3.0).round());
    let small: turbodot::gogo::SizeEpx = turbodot::gogo::SizeEpx::new(WINDOW_SIZE_EPX.w.0, view.0);
    program.frame(small, 1.0 / 60.0);
    // Inside the low window, whatever its height.
    program.wheel(PointEpx::new(300.0, view.0 / 2.0), -100.0, Mods::NONE);
    for _ in 0..60 {
        program.frame(small, 1.0 / 60.0);
    }
    assert!(about(&program) <= view, "scrolled to its end");
}

/// A notch of the wheel zooms by 4% until Settings says another, which
/// the next start has too. Two fingers on a touchpad zoom as far as they move.
///
/// Red when Settings keeps a step that no part goes by, or when two fingers
/// zoom by it.
#[test]
fn settings_sets_how_far_a_notch_goes() {
    let place: Place = Place::new("zoom_step", &["one.rs"]);
    let mut program: Program<AppState> = place.start();
    rest(&mut program);
    let tree: PointEpx = tree_rect(&program, TREE.lists).center();
    let level = |program: &Program<AppState>| program.app().settings.zoom.of(zoom_parts::PROJECT_TREE);
    zoom_at(&mut program, tree, 1.0);
    assert!((level(&program) - 1.04).abs() < 0.0001, "{}", level(&program));
    assert!(program.zoom(tree, ZoomBy::Factor(1.5)));
    assert!((level(&program) - 1.56).abs() < 0.0001, "{}", level(&program));

    let start = storvald::Start { data_folder: Some(place.data.clone()), ..Default::default() };
    let mut settings: Program<AppState> = storvald::program_on(SettingsPage::default(), start).expect("the pages can be shown");
    rest(&mut settings);
    let says = |program: &Program<AppState>| program.ui().text_of(SETTINGS.wheel_step).expect("a percent").to_string();
    let press = |program: &mut Program<AppState>, node: NodeId| {
        program.tap(node, program_clock());
        rest(program);
    };
    assert_eq!(says(&settings), "4%");
    for _ in 0..4 {
        press(&mut settings, SETTINGS.smaller_step);
    }
    assert_eq!(says(&settings), "1%", "the least");
    for _ in 0..5 {
        press(&mut settings, SETTINGS.larger_step);
    }
    assert_eq!(says(&settings), "10%");
    press(&mut settings, SETTINGS.reset_step);
    assert_eq!(says(&settings), "4%");
    for (words, step) in [("7", "7%"), ("90", "25%"), ("-3", "1%"), ("far", "1%"), ("4", "4%")] {
        press(&mut settings, SETTINGS.wheel_step);
        for letter in words.chars() {
            settings.key(Key::Char(letter), Mods::NONE);
        }
        settings.key(Key::Enter, Mods::NONE);
        rest(&mut settings);
        assert_eq!(says(&settings), step, "typed {words:?}");
    }
    press(&mut settings, SETTINGS.smaller_step);
    press(&mut settings, SETTINGS.smaller_step);
    drop(settings);
    drop(program);

    let mut again: Program<AppState> = place.start();
    rest(&mut again);
    again.app_mut().set_zoom(zoom_parts::PROJECT_TREE, 1.0);
    rest(&mut again);
    zoom_at(&mut again, tree, 1.0);
    assert!((level(&again) - 1.02).abs() < 0.0001, "{}", level(&again));
}

/// The window drawn on a real GPU with its parts zoomed: a page larger than its
/// pane stays in it. Leaves `target/pictures/zoom.png` and `zoom_settings.png`
/// to look at.
///
/// Red when a zoomed page is drawn over the toolbar above it or the text beside
/// it.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn zoomed_parts_are_drawn_in_their_places() {
    let place: Place = Place::new("zoom_drawn", &["main.rs"]);
    let page: &str = "View menu background=#C02020 {\n    Column padding=12, spacing=8 {\n        Label hello text=\"Moon Lander\", font_size=22, font_color=white\n        Button play text=\"Play\", width=160\n        Slider fuel width=160, min=0, max=10, value=6\n    }\n}\n";
    std::fs::write(place.folder.join("menu.gogo"), page).expect("the file can be written");
    let mut program: Program<AppState> = started(&place);
    tap(&mut program, &RowKey::File("menu.gogo".to_string()));
    until(&mut program, |program| file_ui(program, "menu.gogo").layout().is_some_and(|layout| layout.rect(FILE.preview).h > Epx::ZERO));
    for (part, level) in [(zoom_parts::TEXT, 1.4), (zoom_parts::PROJECT_TREE, 1.25), (zoom_parts::TABS, 1.2), (zoom_parts::UI_PREVIEW, 2.0)] {
        program.app_mut().set_zoom(part, level);
    }
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        frame(&mut program);
    }
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let pictures: &std::path::Path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    picture.save_png(&pictures.join("zoom.png")).expect("the picture is saved");
    let pane: RectEpx = file_ui(&program, "menu.gogo").layout().expect("laid out").rect(FILE.preview);
    let is_red = |x: Epx, y: Epx| picture.at(x.0 as u32, y.0 as u32) == [0xC0, 0x20, 0x20, 0xFF];
    assert!(is_red(pane.right() - Epx(8.0), pane.bottom() - Epx(20.0)), "the page fills its pane");
    assert!((0..pane.h.0 as u32).step_by(7).all(|down| !is_red(pane.x - Epx(8.0), pane.y + Epx(down as f32))), "not over the text");
    assert!((0..pane.w.0 as u32).step_by(7).all(|across| !is_red(pane.x + Epx(across as f32), pane.y + Epx(10.0))), "not over the toolbar");

    let mut program: Program<AppState> = storvald::program_on(SettingsPage::default(), storvald::Start::default()).expect("the pages can be shown");
    program.app_mut().set_zoom(zoom_parts::TEXT, 1.331);
    program.app_mut().set_zoom(zoom_parts::TERMINAL, 0.5);
    rest(&mut program);
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    picture.save_png(&pictures.join("zoom_settings.png")).expect("the picture is saved");
}
