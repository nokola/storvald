//! Storvald's settings page and about page, run with no window. The program
//! is started on the settings page, with Home not under it (`program_on`);
//! Home has its own tests (`home.rs`).

use std::path::{Path, PathBuf};

use storvald::about_page::AboutPage;
use storvald::settings::{GogoPreview, Settings, UpdatesFrom};
use storvald::settings_page::SettingsPage;
use storvald::settings_window_page::SettingsWindowPage;
use storvald::ui::{about_page, gogo_edit_bar, settings_page, settings_window_page};
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use turbodot::gogo::runtime::SELECTED;
use turbodot::gogo::{NodeId, RectEpx};
use turbodot::prelude::Epx;
use turbodot::{EditBarPage, Gpu, Picture, Program};

/// Nodes of settings page.
const SETTINGS: settings_page::Names = settings_page::NAMES;
/// Nodes of about page.
const ABOUT: about_page::Names = about_page::NAMES;
/// The Settings window's page: the title bar, and Settings under it.
const WINDOW: settings_window_page::Names = settings_window_page::NAMES;

/// One frame at size window opens at, `dt` seconds after last.
fn frame(program: &mut Program<AppState>, dt: f32) -> bool {
    program.frame(WINDOW_SIZE_EPX, dt)
}

/// Frames until no page is on its way in or out any more.
fn let_the_slides_end(program: &mut Program<AppState>) {
    for _ in 0..60 {
        frame(program, 0.016);
        if !program.is_page_arriving_or_leaving() {
            return;
        }
    }
    panic!("a page is still on its way after a second");
}

/// Program open on the settings page, once that page has slid in, with what
/// is kept between runs in `data_folder`.
fn shown_with(data_folder: Option<&Path>) -> Program<AppState> {
    let start: Start = Start { data_folder: data_folder.map(Path::to_path_buf), ..Start::default() };
    let mut program: Program<AppState> = storvald::program_on(SettingsPage::default(), start).expect("the pages can be shown");
    frame(&mut program, 0.0);
    let_the_slides_end(&mut program);
    program
}

/// As `shown_with`, with a first start's settings, kept nowhere.
fn shown() -> Program<AppState> {
    shown_with(None)
}

/// "Folder names in tabs" is off at a first start. A press on its switch turns
/// it over and keeps that: the next start has it so, its switch too, and a
/// press turns it back.
///
/// Red when the switch writes nothing, or opens on the side it did not have.
#[test]
fn a_switch_keeps_its_side_for_the_next_start() {
    let folder: PathBuf = std::env::temp_dir().join(format!("storvald_settings_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the temporary folder can be written");
    let switch: NodeId = SETTINGS.folder_names.root;
    for is_on in [false, true, false] {
        let mut program: Program<AppState> = shown_with(Some(&folder));
        assert_eq!((program.app().settings.shows_folder_names_in_tabs, program.ui().is_checked(SETTINGS.folder_names.root)), (is_on, is_on));
        program.tap(switch, 1.0);
        frame(&mut program, 0.016);
        assert_eq!(program.app().settings.shows_folder_names_in_tabs, !is_on);
        assert_eq!(Settings::read(&folder.join("settings.json")).shows_folder_names_in_tabs, !is_on, "kept");
        assert_eq!(program.ui().text_of(SETTINGS.note), Some(""));
    }
    let program: Program<AppState> = shown_with(Some(&folder));
    assert_eq!(program.ui().layout().expect("laid out").rect(SETTINGS.go_back).h, Epx::ZERO, "no version to go back to");
    let _ = std::fs::remove_dir_all(&folder);
}

/// "Updates" is a local build at a first start of a program a person built.
/// Each pick is kept for the next start, whose list shows it, and the words
/// under the title say what it does.
///
/// Red when a pick writes nothing or another than the one pressed, or the
/// list opens on another.
#[test]
fn where_updates_come_from_is_kept_for_the_next_start() {
    let folder: PathBuf = std::env::temp_dir().join(format!("storvald_updates_from_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the temporary folder can be written");
    let rows: [(NodeId, UpdatesFrom, &str); 4] = [
        (SETTINGS.pre_release, UpdatesFrom::PreRelease, "Get each new build, before it is released"),
        (SETTINGS.off, UpdatesFrom::Off, "Stay on this version"),
        (SETTINGS.stable, UpdatesFrom::Stable, "Get each new version of Storvald"),
        (SETTINGS.local_build, UpdatesFrom::LocalBuild, "Open Storvald's sources as a project, and each change to them is built"),
    ];
    let (mut before, mut said): (UpdatesFrom, &str) = (UpdatesFrom::LocalBuild, rows[3].2);
    for (row, from, says) in rows {
        let mut program: Program<AppState> = shown_with(Some(&folder));
        assert_eq!((program.app().updates_from(), program.ui().text_of(SETTINGS.updates_about)), (before, Some(said)));
        let shown: NodeId = rows.iter().find(|(_, from, _)| *from == before).expect("a row").0;
        assert!(program.ui().runtime.has(shown, SELECTED), "the list shows {before:?}");
        program.tap(SETTINGS.updates, 1.0);
        frame(&mut program, 0.016);
        program.tap(row, 1.2);
        frame(&mut program, 0.016);
        assert_eq!((program.app().updates_from(), program.ui().text_of(SETTINGS.updates_about)), (from, Some(says)));
        assert_eq!(Settings::read(&folder.join("settings.json")).updates, Some(from), "kept");
        assert_eq!(program.ui().text_of(SETTINGS.note), Some(""));
        assert_eq!(program.ui().layout().expect("laid out").rect(SETTINGS.sources_open).h, Epx::ZERO, "no sources are open");
        (before, said) = (from, says);
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// "Gogo UI preview" opens on its first pick at a first start. Each pick is
/// kept for the next start, whose list shows it, and the words under the title
/// say what it does.
///
/// Red when a pick writes nothing or another than the one pressed, or the list
/// opens on another.
#[test]
fn how_a_gogo_file_opens_is_kept_for_the_next_start() {
    let folder: PathBuf = std::env::temp_dir().join(format!("storvald_gogo_preview_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the temporary folder can be written");
    let rows: [(NodeId, GogoPreview, &str); 3] = [
        (SETTINGS.preview_off, GogoPreview::Off, "A .gogo file shows its preview after you press Preview over the file"),
        (SETTINGS.preview_on, GogoPreview::On, "Every .gogo file you open shows its preview"),
        (SETTINGS.preview_on_for_file_open, GogoPreview::OnForFileOpen, "A .gogo file you open shows its preview. A file that Pick in Run live opens shows its text only"),
    ];
    let (mut before, mut said): (GogoPreview, &str) = (GogoPreview::OnForFileOpen, rows[2].2);
    for (row, preview, says) in rows {
        let mut program: Program<AppState> = shown_with(Some(&folder));
        assert_eq!((program.app().settings.gogo_preview, program.ui().text_of(SETTINGS.gogo_preview_about)), (before, Some(said)));
        let shown: NodeId = rows.iter().find(|(_, preview, _)| *preview == before).expect("a row").0;
        assert!(program.ui().runtime.has(shown, SELECTED), "the list shows {before:?}");
        program.tap(SETTINGS.gogo_preview, 1.0);
        frame(&mut program, 0.016);
        program.tap(row, 1.2);
        frame(&mut program, 0.016);
        assert_eq!((program.app().settings.gogo_preview, program.ui().text_of(SETTINGS.gogo_preview_about)), (preview, Some(says)));
        assert_eq!(Settings::read(&folder.join("settings.json")).gogo_preview, preview, "kept");
        assert_eq!(program.ui().text_of(SETTINGS.note), Some(""));
        (before, said) = (preview, says);
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// About button opens about page over settings page. A back request returns
/// to settings page.
#[test]
fn about_opens_over_the_settings_and_back_returns_to_them() {
    let mut program: Program<AppState> = shown();
    program.tap(SETTINGS.about_button, 2.0);
    assert_eq!(program.depth(), 2);
    assert!(program.page::<AboutPage>().is_some(), "the about page is on screen");
    assert_eq!(program.ui().text_of(ABOUT.about_version), Some(program.app().carried_line().as_str()));
    assert!(program.is_page_arriving_or_leaving(), "the about page slides in");
    assert_eq!(program.drawn_page_count(), 2, "the settings page shows under the page that slides in");
    let_the_slides_end(&mut program);
    assert_eq!(program.drawn_page_count(), 1, "the about page covers the screen: the settings page is drawn no more");

    assert!(program.back(), "the about page leaves");
    assert_eq!(program.depth(), 1);
    assert_eq!(program.drawn_page_count(), 2, "the about page shows over the settings while it slides out");
    let_the_slides_end(&mut program);
    assert_eq!(program.drawn_page_count(), 1, "the about page is gone");
    assert!(program.page::<SettingsPage>().is_some());
}

/// Back request on first page is not used: nothing is before it.
#[test]
fn back_on_the_first_page_is_not_used() {
    let mut program: Program<AppState> = shown();
    assert!(!program.back());
    assert_eq!(program.depth(), 1);
    assert!(program.page::<SettingsPage>().is_some());
}

/// About page's own Back button goes the road of the back key.
#[test]
fn the_back_button_of_the_about_page_returns_to_the_settings() {
    let mut program: Program<AppState> = shown();
    program.tap(SETTINGS.about_button, 1.0);
    let_the_slides_end(&mut program);
    program.tap(ABOUT.back_button, 2.0);
    assert_eq!(program.depth(), 1);
    assert!(program.page::<SettingsPage>().is_some());
    let_the_slides_end(&mut program);
    assert_eq!(program.drawn_page_count(), 1);
}

/// Pages drawn on a real GPU: each has its color and its letters. Leaves
/// pictures at `target/pictures/settings_page.png` and `about_page.png` to
/// look at.
///
/// Needed because the tests above read the layout and the texts, and a
/// page whose numbers are right can still draw nothing.
///
/// Ignored unless asked for: it needs a GPU adapter, which a hosted test
/// machine may not have, and a test that returned early there would count
/// as passed without having run. On a machine with a GPU:
///
///     cargo test -p storvald -- --include-ignored
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_pages_are_drawn_as_their_files_say() {
    const BACK: [u8; 4] = [0x26, 0x28, 0x2E, 0xFF];
    const INK: [u8; 4] = [0xE3, 0xE6, 0xEC, 0xFF];

    /// How many text-colored pixels `picture` has inside `r`.
    fn ink_in(picture: &Picture, r: RectEpx) -> usize {
        let (x0, y0, x1, y1) = (r.x.0 as u32, r.y.0 as u32, ((r.x + r.w).0 as u32).min(picture.width), ((r.y + r.h).0 as u32).min(picture.height));
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) == INK).count()
    }

    let mut program: Program<AppState> = shown();
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
    let picture: Picture = gpu.draw_program(&mut program).expect("the settings page is drawn");
    picture.save_png(&Path::new(pictures).join("settings_page.png")).expect("the picture is saved");
    assert_eq!((picture.width, picture.height), (WINDOW_SIZE_EPX.w.0 as u32, WINDOW_SIZE_EPX.h.0 as u32));
    assert_eq!(picture.at(picture.width - 4, picture.height - 4), BACK);
    for (name, node, least) in [("folderNamesTitle", SETTINGS.folder_names_title, 50), ("aboutButton", SETTINGS.about_button, 5)] {
        let r: RectEpx = program.ui().layout().expect("laid out").rect(node);
        let ink: usize = ink_in(&picture, r);
        assert!(ink > least, "`{name}` draws its letters: {ink} text-colored pixels in {r:?}");
    }

    // A switch has the accent color on "On" only.
    let accent_in_the_switch = |program: &mut Program<AppState>| -> usize {
        const ACCENT: [u8; 4] = [0x4D, 0x8D, 0xFF, 0xFF];
        let picture: Picture = gpu.draw_program(program).expect("the settings page is drawn");
        picture.save_png(&Path::new(pictures).join("settings_switch.png")).expect("the picture is saved");
        let r: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.folder_names.root);
        (r.y.0 as u32..r.bottom().0 as u32).flat_map(|y| (r.x.0 as u32..r.right().0 as u32).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) == ACCENT).count()
    };
    assert_eq!(accent_in_the_switch(&mut program), 0, "off");
    program.tap(SETTINGS.folder_names.root, 1.0);
    // Its plate slides for a quarter of a second.
    (0..30).for_each(|_| _ = frame(&mut program, 0.016));
    assert!(accent_in_the_switch(&mut program) > 300, "on");

    program.tap(SETTINGS.about_button, 1.0);
    let_the_slides_end(&mut program);
    let picture: Picture = gpu.draw_program(&mut program).expect("the about page is drawn");
    picture.save_png(&Path::new(pictures).join("about_page.png")).expect("the picture is saved");
    assert_eq!(picture.at(picture.width - 4, picture.height - 4), BACK, "the about page covers the screen");
    assert_eq!(picture.at(4, picture.height - 4), BACK, "nothing of the settings page shows through");
    for (name, node, least) in [("aboutTitle", ABOUT.about_title, 50), ("aboutText", ABOUT.about_text, 50), ("backButton", ABOUT.back_button, 5)] {
        let r: RectEpx = program.ui().layout().expect("laid out").rect(node);
        let ink: usize = ink_in(&picture, r);
        assert!(ink > least, "`{name}` draws its letters: {ink} text-colored pixels in {r:?}");
    }

    // The Settings window as it shows: its title bar, and Settings under it.
    let mut window: Program<AppState> = storvald::program_on(SettingsWindowPage::default(), Start::default()).expect("the pages can be shown");
    frame(&mut window, 0.0);
    let_the_slides_end(&mut window);
    let picture: Picture = gpu.draw_program(&mut window).expect("the Settings window's page is drawn");
    picture.save_png(&Path::new(pictures).join("settings_window_page.png")).expect("the picture is saved");
    let bar: RectEpx = window.ui().layout().expect("laid out").rect(WINDOW.title_bar);
    let title: RectEpx = window.ui().layout().expect("laid out").rect(WINDOW.window_title);
    let setting: RectEpx = window.child_page_ui(WINDOW.content).expect("Settings under the title bar").layout().expect("laid out").rect(SETTINGS.folder_names_title);
    assert!(setting.y >= bar.bottom(), "the first setting is under the bar: {setting:?}, {bar:?}");
    // The title is one small word: few of its pixels have the full color.
    for (name, r, least) in [("windowTitle", title, 5), ("folderNamesTitle", setting, 50)] {
        let ink: usize = ink_in(&picture, r);
        assert!(ink > least, "`{name}` draws its letters: {ink} text-colored pixels in {r:?}");
    }
}

/// Program holds gogo's edit bar as Storvald's build compiled it: page and
/// every node a host drives, so a raised field shows the bar with the
/// build's own labels.
#[test]
fn the_program_has_the_edit_bar_its_build_compiled() {
    let bar: EditBarPage = shown().edit_bar_page();
    let names: gogo_edit_bar::Names = gogo_edit_bar::NAMES;
    assert!(std::ptr::eq(bar.page, &gogo_edit_bar::PAGE), "the build's own page");
    assert_eq!([bar.bar, bar.cut, bar.copy, bar.paste, bar.all], [names.bar, names.cut, names.copy, names.paste, names.all]);
}


/// The CPU draws Storvald's two pages as the GPU does: a window that
/// opens with a CPU-drawn page (`DrawWith::CpuThenGpuOnWindows`) shows
/// no jump when the GPU's first frame replaces it.
///
/// Of a picture's pixels at most one in two thousand may differ by more
/// than 32 of 255 in a channel: an edge's last shade, never a letter or
/// a box out of place.
#[cfg(target_os = "windows")]
#[test]
fn the_cpu_draws_both_pages_as_the_gpu_does() {
    /// How many pixels of `cpu` are more than 32 of 255 away from `gpu`
    /// in a channel.
    fn far_apart(cpu: &Picture, gpu: &Picture) -> usize {
        assert_eq!((cpu.width, cpu.height), (gpu.width, gpu.height));
        (0..cpu.height).flat_map(|y| (0..cpu.width).map(move |x| (x, y))).filter(|&(x, y)| {
            let (ours, theirs): ([u8; 4], [u8; 4]) = (cpu.at(x, y), gpu.at(x, y));
            (0..3).any(|channel| ours[channel].abs_diff(theirs[channel]) > 32)
        }).count()
    }

    let mut program: Program<AppState> = shown();
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let pixels: usize = (WINDOW_SIZE_EPX.w.0 * WINDOW_SIZE_EPX.h.0) as usize;

    let by_gpu: Picture = gpu.draw_program(&mut program).expect("the settings page is drawn");
    let by_cpu: Picture = turbodot::debug_cpu_picture(&mut program).expect("the settings page is drawn on the CPU");
    let far: usize = far_apart(&by_cpu, &by_gpu);
    assert!(far <= pixels / 2000, "the settings page: {far} of {pixels} pixels are far from the GPU's");

    program.tap(SETTINGS.about_button, 1.0);
    let_the_slides_end(&mut program);
    let by_gpu: Picture = gpu.draw_program(&mut program).expect("the about page is drawn");
    let by_cpu: Picture = turbodot::debug_cpu_picture(&mut program).expect("the about page is drawn on the CPU");
    let far: usize = far_apart(&by_cpu, &by_gpu);
    assert!(far <= pixels / 2000, "the about page: {far} of {pixels} pixels are far from the GPU's");
}
