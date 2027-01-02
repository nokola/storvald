//! Storvald's first page, Home, run with no window: its menu, its
//! buttons' looks, its stars, its folder buttons and recent projects,
//! and the way to the settings page and back.

use std::path::{Path, PathBuf};

use storvald::home_page::{GONE_NOTE, HomePage, MUSIC, OPEN_EXISTING_TITLE, OPENED_NOTE, STAR_COUNT, UNDO_SHOWS_SEC};
use storvald::settings::Settings;
use storvald::settings_page::{KEY_FOLDER_TITLE, SETTINGS_WINDOW, SettingsPage};
use storvald::ui::{home_page, settings_page, settings_window_page};
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, NodeId, Phase, PointEpx, RectEpx, prop};
use turbodot::prelude::{Epx, ItemKey, SizeEpx};
use turbodot::{Gpu, Picture, PlatformAsk, Program, SoundAsk, WindowId, WindowsAsk};

use crate::place::own_folder::own_folder;

/// Nodes of Home.
const HOME: home_page::Names = home_page::NAMES;
/// Nodes of settings page.
const SETTINGS: settings_page::Names = settings_page::NAMES;
/// The Settings window's page: the title bar, and Settings under it.
const WINDOW: settings_window_page::Names = settings_window_page::NAMES;

/// The menu's buttons that show, top to bottom.
const BUTTONS: [NodeId; 3] = [HOME.new_app, HOME.open_existing, HOME.settings];

/// One frame at size window opens at, `dt` seconds after last.
///
/// Returns whether the program asks for another frame.
fn frame(program: &mut Program<AppState>, dt: f32) -> bool {
    program.frame(WINDOW_SIZE_EPX, dt)
}

/// Program after its first frame, on Home, with a first start's
/// settings, kept nowhere.
fn shown() -> Program<AppState> {
    shown_with(None)
}

/// As `shown`, with its settings read from `data_folder` and kept
/// there.
fn shown_with(data_folder: Option<PathBuf>) -> Program<AppState> {
    // Home alone, with no window's page around it: these are the tests
    // of this one page. The window's tabs have `tests/shell.rs`.
    let mut program: Program<AppState> = storvald::program_on(HomePage::default(), Start { data_folder, ..Start::default() }).expect("the pages can be shown");
    frame(&mut program, 0.0);
    program
}

/// A folder of one test's own in the system's temporary folder, empty.
fn test_folder(name: &str) -> PathBuf {
    own_folder(&format!("home_{name}"))
}

/// A folder named `name` made inside `parent`: a project's.
fn project_in(parent: &Path, name: &str) -> PathBuf {
    let folder: PathBuf = parent.join(name);
    std::fs::create_dir_all(&folder).expect("the project's folder can be made");
    folder
}

/// Paths of the recent projects' rows, top to bottom.
fn recent_rows(program: &Program<AppState>) -> Vec<String> {
    let rows: Vec<NodeId> = program.ui().rows(HOME.projects);
    rows.into_iter()
        .map(|row| match program.ui().row_key(row) {
            Some(ItemKey::Str(path)) => path.clone(),
            other => panic!("a row's key is its path: {other:?}"),
        })
        .collect()
}

/// Presses `button` and answers the folder dialog it asks for with
/// `folder`, as the device would.
fn pick(program: &mut Program<AppState>, button: NodeId, folder: Option<&Path>, t: f64) {
    program.tap(button, t);
    assert!(matches!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { .. })), "the button asks for a folder");
    assert!(program.folder_picked(folder.map(Path::to_path_buf)), "Home waits for the folder");
    frame(program, 1.0 / 60.0);
}

/// Frames for `seconds`, 60 a second.
fn run(program: &mut Program<AppState>, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        frame(program, 1.0 / 60.0);
    }
}

/// Calls `call` with Storvald's Settings window in turn: the page on screen, a
/// frame and a tap in it are that window's.
#[track_caller]
fn in_settings<R>(program: &mut Program<AppState>, call: impl FnOnce(&mut Program<AppState>) -> R) -> R {
    let window: WindowId = program.window_named(&SETTINGS_WINDOW).expect("the Settings window is open");
    program.in_window(window, call).expect("an open window")
}

/// Home page's own struct.
fn home(program: &Program<AppState>) -> &HomePage {
    program.page::<HomePage>().expect("Home is on screen")
}

/// Where Home's stars are while another page is over it.
fn places_under(program: &mut Program<AppState>) -> Vec<(f32, f32, f32)> {
    let mut places: Vec<(f32, f32, f32)> = Vec::new();
    assert!(program.with_page::<HomePage>(|home, _| places = home.star_places()), "Home is under the page on screen");
    places
}

fn rect(program: &Program<AppState>, node: NodeId) -> RectEpx {
    program.ui().layout().expect("laid out").rect(node)
}

/// Background `node` is drawn with now.
fn background(program: &Program<AppState>, node: NodeId) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    program.ui().kept.look().get(&program.ui().page, node, prop::BACKGROUND)
}

/// Moves the mouse to the middle of `node`, then presses there, then
/// lets go and moves the mouse to `away`, and holds each look to be
/// whole one frame later: the background a half second after is the
/// same one.
///
/// Returns the three backgrounds: as `node` lay, under the mouse, and
/// pressed.
fn looks_with_no_blend(program: &mut Program<AppState>, node: NodeId, away: PointEpx, t: f64) -> [Option<Color_Straight_Srgb_4xU8_RGBA>; 3] {
    let one_frame: f32 = 1.0 / 60.0;
    let at: RectEpx = rect(program, node);
    let middle: PointEpx = PointEpx { x: at.x + at.w * 0.5, y: at.y + at.h * 0.5 };
    let lying: Option<Color_Straight_Srgb_4xU8_RGBA> = background(program, node);

    program.hover(middle);
    run(program, one_frame);
    let hovered: Option<Color_Straight_Srgb_4xU8_RGBA> = background(program, node);
    run(program, 0.5);
    assert_eq!(background(program, node), hovered, "under the mouse: the look one frame after the mouse came was the whole look");

    program.touch(Phase::Down, middle, t);
    run(program, one_frame);
    let pressed: Option<Color_Straight_Srgb_4xU8_RGBA> = background(program, node);
    run(program, 0.5);
    assert_eq!(background(program, node), pressed, "pressed: the look one frame after the press was the whole look");

    // The press ends off the box, so it activates nothing.
    program.touch(Phase::Move, away, t + 0.6);
    program.touch(Phase::Up, away, t + 0.7);
    program.hover(away);
    run(program, one_frame);
    assert_eq!(background(program, node), lying, "as it lay, one frame after the mouse left");
    [lying, hovered, pressed]
}

/// The program opens on Home: its title, its buttons one under the
/// other at the left, the music off, and no recent project.
#[test]
fn the_program_opens_on_home_with_its_menu() {
    let program: Program<AppState> = shown();
    assert_eq!(program.depth(), 1);
    assert!(program.page::<HomePage>().is_some());
    assert_eq!(program.ui().text_of(HOME.title), Some("Storvald"));
    let rects: Vec<RectEpx> = BUTTONS.iter().map(|button| rect(&program, *button)).collect();
    for pair in rects.windows(2) {
        assert!(pair[1].y >= pair[0].y + pair[0].h, "one under the other: {rects:?}");
        assert_eq!(pair[1].x, pair[0].x, "in one column: {rects:?}");
    }
    let menu: RectEpx = rect(&program, HOME.menu);
    let recent: RectEpx = rect(&program, HOME.recent);
    assert!(menu.x + menu.w <= recent.x, "the recent projects are right of the menu: {menu:?}, {recent:?}");
    assert_eq!(program.ui().rows(HOME.projects).len(), 0);
    assert!(rect(&program, HOME.no_recent).w.0 > 0.0, "an empty list says so");
    assert!(!home(&program).is_music_on, "a first start plays no music");
    assert_eq!(program.music(), None);
}

/// A menu button has three looks: as it lies, under the mouse, and
/// pressed. Each is whole in the frame after the mouse came, pressed
/// or left: no blend from one to the next.
///
/// Needed because a mouse that runs down the menu is over a button
/// for a few frames: a look that blends in is never whole, and the
/// menu reads as slow.
///
/// Red when its style (`MenuButton`) loses `when hovered` or `when
/// held`, or gets a `transition`.
#[test]
fn a_menu_button_looks_hovered_under_the_mouse_and_pressed_under_a_press() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    let away: PointEpx = PointEpx { x: rect(&program, HOME.recent).x + turbodot::gogo::Epx(200.0), y: turbodot::gogo::Epx(600.0) };
    let [lying, hovered, pressed] = looks_with_no_blend(&mut program, HOME.new_app, away, 2.0);
    assert_ne!(hovered, lying, "under the mouse");
    assert_ne!(pressed, hovered, "pressed");
    assert_ne!(pressed, lying);
}

/// The menu's buttons take the mouse 7 past their plates, half the 14
/// between two of them, so a mouse that crosses the menu is over one
/// button all the way: from 7 above the first plate to 7 under the last,
/// at every height, the one button whose plate is nearer is lit. No
/// button moved or grew for it.
///
/// Needed because a mouse that moves fast over buttons with room between
/// them lights none up while it is over that room, and the menu reads
/// as slow.
///
/// Red when `MenuButton` loses its `touch_margin=7`.
#[test]
fn the_mouse_is_over_a_menu_button_all_the_way_down_the_menu() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    let plates: Vec<RectEpx> = BUTTONS.iter().map(|button| rect(&program, *button)).collect();
    assert_eq!(plates.iter().map(|plate| (plate.x.0, plate.y.0, plate.w.0, plate.h.0)).collect::<Vec<_>>(), [(48.0, 160.0, 264.0, 52.0), (48.0, 226.0, 264.0, 52.0), (48.0, 292.0, 264.0, 52.0)], "the plates are where they are with no margin");

    let lying: Option<Color_Straight_Srgb_4xU8_RGBA> = background(&program, BUTTONS[0]);
    let x: turbodot::gogo::Epx = plates[0].x + plates[0].w * 0.5;
    let lit_at = |program: &mut Program<AppState>, y: f32| -> Vec<usize> {
        program.hover(PointEpx { x, y: turbodot::gogo::Epx(y) });
        run(program, 1.0 / 60.0);
        (0..BUTTONS.len()).filter(|at| background(program, BUTTONS[*at]) != lying).collect()
    };
    let (top, bottom): (f32, f32) = (plates[0].y.0 - 7.0, plates[2].y.0 + plates[2].h.0 + 7.0);
    let mut y: f32 = top + 0.5;
    while y < bottom {
        // The button whose plate ends nearest above or starts nearest
        // below: each takes 7 of the 14 between two plates.
        let nearer: usize = plates.iter().position(|plate| y < plate.y.0 + plate.h.0 + 7.0).expect("y is above the last margin's end");
        assert_eq!(lit_at(&mut program, y), [nearer], "at y {y}: the one button the mouse is over is lit");
        y += 1.0;
    }
    assert_eq!(lit_at(&mut program, top - 1.0), [] as [usize; 0], "8 above the first plate");
    assert_eq!(lit_at(&mut program, bottom + 1.0), [] as [usize; 0], "8 under the last plate");

    // A press in the room between two plates presses the nearer button.
    let between: PointEpx = PointEpx { x, y: plates[0].y + plates[0].h + turbodot::gogo::Epx(3.0) };
    program.hover(between);
    run(&mut program, 1.0 / 60.0);
    let hovered: Option<Color_Straight_Srgb_4xU8_RGBA> = background(&program, BUTTONS[0]);
    program.touch(Phase::Down, between, 9.0);
    run(&mut program, 1.0 / 60.0);
    assert!(background(&program, BUTTONS[0]) != hovered && background(&program, BUTTONS[0]) != lying, "pressed 3 under the first plate: the first button is held");
    assert_eq!(background(&program, BUTTONS[1]), lying);
}

/// No look of Storvald blends under the mouse or under a press: a row
/// of the recent projects and a small button (the settings page's
/// "About") show the whole look one frame after, as a menu button
/// does.
///
/// Needed because a look that fades in reads as a program that
/// answers late (the user, 2026-12-14: "I want all hovers to be
/// instant, helps with perceived performance").
///
/// Red when `ProjectBox` or `QuietButton` gets a `transition`.
#[test]
fn no_look_blends_under_the_mouse_or_a_press() {
    let folder: PathBuf = test_folder("no_blend");
    let lander: PathBuf = project_in(&folder, "Moon Lander");
    let mut program: Program<AppState> = shown_with(Some(folder.join("settings.json")));
    run(&mut program, 1.0);
    pick(&mut program, HOME.open_existing, Some(&lander), 2.0);
    run(&mut program, 0.5);
    let row: NodeId = program.ui().rows(HOME.projects)[0];
    let away: PointEpx = PointEpx { x: rect(&program, HOME.recent).x + turbodot::gogo::Epx(200.0), y: turbodot::gogo::Epx(600.0) };
    let [lying, hovered, pressed] = looks_with_no_blend(&mut program, row, away, 3.0);
    assert!(hovered != lying && pressed != hovered && pressed != lying, "a recent project's box has three looks: {lying:?}, {hovered:?}, {pressed:?}");
    assert_eq!(recent_rows(&program), [lander.display().to_string()], "the press that ended off the row opened nothing");

    // The settings page alone: in Storvald it shows under the title bar of
    // its window.
    let mut settings: Program<AppState> = storvald::program_on(SettingsPage::default(), storvald::Start::default()).expect("the pages can be shown");
    run(&mut settings, 1.0);
    let [lying, hovered, pressed] = looks_with_no_blend(&mut settings, SETTINGS.about_button, away, 7.0);
    assert!(hovered != lying && pressed != hovered && pressed != lying, "a small button has three looks: {lying:?}, {hovered:?}, {pressed:?}");
    assert!(settings.page::<SettingsPage>().is_some(), "the press that ended off the button opened nothing");
    let _ = std::fs::remove_dir_all(&folder);
}

/// "Settings" opens the settings page in a window of its own, and Home stays
/// as it is. A second press opens no second window. The close button in the
/// page's title bar closes the window.
///
/// Red when Settings covers Home, so that no setting can be watched as it
/// changes the page it was opened from.
#[test]
fn settings_opens_in_a_window_of_its_own_and_its_button_closes_it() {
    let mut program: Program<AppState> = shown();
    program.tap(HOME.settings, 1.0);
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::Open { name, .. }) if name == SETTINGS_WINDOW));
    assert_eq!((program.depth(), program.window_count()), (1, 2));
    assert!(program.page::<HomePage>().is_some(), "Home is on screen in its window");
    run(&mut program, 1.0);
    in_settings(&mut program, |program| {
        run(program, 1.0);
        assert!(program.child_page::<SettingsPage>(WINDOW.content).is_some(), "Settings shows under the window's title bar");
    });
    program.tap(HOME.settings, 3.0);
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::BringToFront { .. })), "the open window comes to the front");
    assert_eq!(program.window_count(), 2);

    in_settings(&mut program, |program| program.tap(WINDOW.close_window, 5.0));
    let settings: WindowId = program.window_named(&SETTINGS_WINDOW).expect("open until the loop closes it");
    assert_eq!(program.take_platform_ask_of_window(), Some((PlatformAsk::AskToCloseWindow, settings)), "the ask is about the Settings window");
    // As the loop does: its pages let it close, and it closes.
    assert!(program.may_close_window(settings));
    program.close_window(settings);
    assert_eq!((program.window_count(), program.window_named(&SETTINGS_WINDOW)), (1, None));
    assert!(program.page::<HomePage>().is_some());
}

/// "Signing keys" keeps the folder the person picks, and says it. Closed with
/// no folder, the dialog changes nothing.
#[test]
fn the_folder_of_the_signing_keys_is_kept() {
    let data: PathBuf = std::env::temp_dir().join(format!("storvald_home_keys_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let mut program: Program<AppState> = storvald::program_on(SettingsPage::default(), storvald::Start { data_folder: Some(data.clone()), ..storvald::Start::default() }).expect("the pages can be shown");
    run(&mut program, 1.0);
    assert_eq!(program.ui().text_of(SETTINGS.pick_key_folder), Some("Select folder"));
    program.tap(SETTINGS.pick_key_folder, 2.0);
    assert_eq!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { title: KEY_FOLDER_TITLE.to_string() }));
    let keys: PathBuf = data.join("keys");
    assert!(program.folder_picked(Some(keys.clone())));
    let shown = |program: &Program<AppState>| [SETTINGS.keys_about, SETTINGS.pick_key_folder].map(|node| program.ui().text_of(node).unwrap_or_default().to_string());
    let kept: [String; 2] = [keys.display().to_string(), "Change".to_string()];
    assert_eq!((shown(&program), storvald::key_folder::read(&data)), (kept.clone(), Some(keys)));
    program.tap(SETTINGS.pick_key_folder, 3.0);
    assert!(program.folder_picked(None));
    assert_eq!(shown(&program), kept);
    let _ = std::fs::remove_dir_all(&data);
}

/// The stars fly while Home is in view, and the program asks for frames
/// for them. Under the settings page they stand still and ask for none.
///
/// Needed because a page with stars draws all the time: a page nobody
/// sees must not keep the program drawing. TurboDot sees to it (it runs
/// no `frame` of a page another page covers); this test holds it to
/// that.
#[test]
fn the_stars_fly_in_view_and_stand_still_under_another_page() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    assert_eq!(home(&program).star_places().len(), STAR_COUNT);
    let before: Vec<(f32, f32, f32)> = home(&program).star_places();
    assert!(frame(&mut program, 0.1), "Home asks for its next frame");
    let after: Vec<(f32, f32, f32)> = home(&program).star_places();
    assert!(before.iter().zip(&after).all(|(was, is)| is.2 < was.2 || is.2 == 1.0), "each star is nearer, or has started again far off");

    assert!(program.with_page::<HomePage>(|_, host| host.nav.go(SettingsPage::default())));
    run(&mut program, 1.0);
    let covered: Vec<(f32, f32, f32)> = places_under(&mut program);
    assert!(!frame(&mut program, 0.1), "no frame is asked for stars nobody sees");
    assert_eq!(places_under(&mut program), covered, "the stars stand still");
}

/// "Open Existing" asks the device for a folder, with a title that says what
/// the folder is for. Nothing else happens until the answer.
///
/// Red when the button's handler asks for nothing.
#[test]
fn open_existing_asks_the_device_for_a_folder() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    program.tap(HOME.open_existing, 2.0);
    assert_eq!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { title: OPEN_EXISTING_TITLE.to_string() }));
    assert_eq!(program.take_platform_ask(), None, "one ask a press");
    assert!(program.is_waiting_for_path(), "Home waits for the answer");
    assert!(program.folder_picked(None), "the dialog closed with no folder");
    assert_eq!(recent_rows(&program), Vec::<String>::new(), "nothing changes");
    assert_eq!(program.ui().text_of(HOME.note), Some(""));
}

/// A folder picked is first among the recent projects, each project
/// once, and the list is there at the next start.
///
/// Red when `folder_picked` opens nothing, when the list is not written
/// into its file, and when Home does not read it at its start.
#[test]
fn a_picked_folder_is_first_among_the_recent_projects_at_this_start_and_the_next() {
    let folder: PathBuf = test_folder("recent");
    let settings_file: PathBuf = folder.join("settings.json");
    let (lander, notes): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "notes"));
    let mut program: Program<AppState> = shown_with(Some(folder.clone()));
    run(&mut program, 1.0);

    pick(&mut program, HOME.open_existing, Some(&lander), 2.0);
    assert_eq!(recent_rows(&program), [lander.display().to_string()]);
    assert_eq!(rect(&program, HOME.no_recent).w.0, 0.0, "the list no longer says it is empty");
    assert_eq!(program.ui().text_of(HOME.note), Some(format!("Moon Lander {OPENED_NOTE}").as_str()));
    pick(&mut program, HOME.open_existing, Some(&notes), 3.0);
    assert_eq!(recent_rows(&program), [notes.display().to_string(), lander.display().to_string()], "the last one opened is first");
    pick(&mut program, HOME.open_existing, Some(&lander), 4.0);
    assert_eq!(recent_rows(&program), [lander.display().to_string(), notes.display().to_string()], "each project once");
    assert_eq!(Settings::read(&settings_file).recent_projects, [lander.clone(), notes.clone()]);

    let next_start: Program<AppState> = shown_with(Some(folder.clone()));
    assert_eq!(recent_rows(&next_start), [lander.display().to_string(), notes.display().to_string()], "there in the first frame of the next start");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A press on a recent project's row opens it again: it moves to the
/// top. A row whose folder is gone says so, and the list stays.
#[test]
fn a_recent_project_s_row_opens_it_again_and_a_gone_folder_says_so() {
    let folder: PathBuf = test_folder("rows");
    let (lander, notes): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "notes"));
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    pick(&mut program, HOME.open_existing, Some(&lander), 2.0);
    pick(&mut program, HOME.open_existing, Some(&notes), 3.0);

    let rows: Vec<NodeId> = program.ui().rows(HOME.projects);
    program.tap(rows[1], 4.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(recent_rows(&program), [lander.display().to_string(), notes.display().to_string()], "the pressed row is first");
    assert_eq!(program.ui().text_of(HOME.note), Some(format!("Moon Lander {OPENED_NOTE}").as_str()));

    std::fs::remove_dir_all(&notes).expect("the project's folder can be deleted");
    let rows: Vec<NodeId> = program.ui().rows(HOME.projects);
    program.tap(rows[1], 5.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(recent_rows(&program), [lander.display().to_string(), notes.display().to_string()], "the list stays");
    assert_eq!(program.ui().text_of(HOME.note), Some(format!("{} {GONE_NOTE}", notes.display()).as_str()));
    let _ = std::fs::remove_dir_all(&folder);
}

/// A first start plays no music, the switch starts it and stops it
/// again, and the switch keeps its side for the next start.
///
/// Red when a first start asks for music, when a flip asks for nothing,
/// when the side is not written, and when Home's start with the switch
/// left on asks for no music or does not move the switch to that side.
#[test]
fn the_music_switch_stops_and_starts_the_music_and_keeps_its_side() {
    let folder: PathBuf = test_folder("music");
    let settings_file: PathBuf = folder.join("settings.json");
    let mut program: Program<AppState> = shown_with(Some(folder.clone()));
    assert_eq!(program.take_sound_ask(), None, "a first start plays nothing");
    assert_eq!(program.music(), None);
    let off_at: RectEpx = rect(&program, HOME.music.thumb);
    run(&mut program, 1.0);
    assert_eq!(rect(&program, HOME.music.thumb), off_at, "it stands on Off from the first frame");

    program.tap(HOME.music.root, 6.0);
    run(&mut program, 0.5);
    assert!(home(&program).is_music_on, "a tap turns the switch on");
    assert_eq!(program.take_sound_ask(), Some(SoundAsk::PlayMusic(MUSIC)));
    assert_eq!(program.take_sound_ask(), None, "one ask a flip");
    assert_eq!(program.music(), Some(MUSIC));
    assert_eq!(program.ui().text_of(HOME.note), Some(""));
    assert!(Settings::read(&settings_file).is_music_on);
    let on_at: RectEpx = rect(&program, HOME.music.thumb);
    assert!(on_at.x < off_at.x, "the plate slid to On, at the left: {off_at:?}, {on_at:?}");

    let mut next_start: Program<AppState> = shown_with(Some(folder.clone()));
    assert!(home(&next_start).is_music_on);
    assert_eq!(next_start.take_sound_ask(), Some(SoundAsk::PlayMusic(MUSIC)), "a switch left on plays at the next start");
    // A switch left on slides to its side as the page opens.
    run(&mut next_start, 1.0);
    assert_eq!(rect(&next_start, HOME.music.thumb), on_at);
    next_start.tap(HOME.music.root, 8.0);
    run(&mut next_start, 0.5);
    assert!(!home(&next_start).is_music_on, "a tap turns it off");
    assert_eq!(next_start.take_sound_ask(), Some(SoundAsk::StopMusic));
    assert_eq!(next_start.music(), None);
    assert!(!Settings::read(&settings_file).is_music_on);
    assert_eq!(rect(&next_start, HOME.music.thumb), off_at);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Each recent project is a box: two side by side where they fit, each with the
/// mark of its tab and a path that stays in it. The X takes the project off the
/// list and opens nothing, here and at the next start. Its folder stays.
///
/// Red when the X opens the project, deletes its folder, or when the project is
/// back after a restart.
#[test]
fn the_x_on_a_recent_project_takes_it_off_the_list() {
    let folder: PathBuf = test_folder("remove");
    let deep: PathBuf = project_in(&folder, "a folder with a long name/and one more with a long name");
    let (lander, notes): (PathBuf, PathBuf) = (project_in(&deep, "Moon Lander"), project_in(&folder, "notes"));
    let data: PathBuf = folder.join("data");
    let mut program: Program<AppState> = shown_with(Some(data.clone()));
    run(&mut program, 1.0);
    pick(&mut program, HOME.open_existing, Some(&notes), 2.0);
    pick(&mut program, HOME.open_existing, Some(&lander), 3.0);
    run(&mut program, 0.5);
    let boxes: Vec<RectEpx> = program.ui().rows(HOME.projects).into_iter().map(|row| rect(&program, row)).collect();
    assert!(boxes[0].y == boxes[1].y && boxes[1].x >= boxes[0].right(), "side by side: {boxes:?}");
    let ui: &turbodot::prelude::PageUi = program.ui();
    let of_first = |words: &str| (0..ui.page.nodes.len()).map(NodeId::from_index).find(|node| ui.text_of(*node) == Some(words) && rect(&program, *node).w.0 > 0.0).map(|node| rect(&program, node));
    let (path, letter): (RectEpx, RectEpx) = (of_first(&lander.display().to_string()).expect("its path"), of_first("M").expect("its letter"));
    assert!(path.right() < boxes[0].right() && letter.x > boxes[0].x && letter.right() < path.x, "in the box: {path:?} {letter:?} {boxes:?}");

    let x: NodeId = HOME.projects.at(program.ui().rows(HOME.projects)[0]).remove;
    program.tap(x, 4.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(recent_rows(&program), [notes.display().to_string()]);
    assert!(rect(&program, HOME.undo_remove).w > Epx::ZERO, "it can be put back");
    assert!(lander.is_dir(), "its folder stays");
    assert_eq!(program.app().tabs.projects.len(), 2, "and its tab");
    drop(program);
    assert_eq!(recent_rows(&shown_with(Some(data))), [notes.display().to_string()], "at the next start too");
}

/// However wide the window, two boxes lie side by side and no more.
///
/// Red when a person has to read along a long row to find a project.
#[test]
fn recent_projects_lie_close_together_in_a_wide_window() {
    let folder: PathBuf = test_folder("wide");
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    for (at, name) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        let project: PathBuf = project_in(&folder, name);
        pick(&mut program, HOME.open_existing, Some(&project), 2.0 + at as f64);
    }
    for (width, across) in [(2560.0, 2), (1100.0, 2), (800.0, 1)] {
        for _ in 0..3 {
            program.frame(SizeEpx { w: Epx(width), h: Epx(800.0) }, 1.0 / 60.0);
        }
        let boxes: Vec<RectEpx> = program.ui().rows(HOME.projects).into_iter().map(|row| rect(&program, row)).collect();
        assert_eq!(boxes.iter().filter(|other| other.y == boxes[0].y).count(), across, "{width} wide: {boxes:?}");
        assert_eq!((boxes[0].x, rect(&program, HOME.recent_title).x), (Epx(360.0 + 48.0), Epx(360.0 + 48.0)), "{width} wide: both beside the menu");
    }
}

/// "Undo" puts the project taken off last back in its place, here and in the
/// settings. It goes away by itself, but not while the mouse or the keyboard is
/// on it, and at once when a project opens; no box moves with it.
///
/// Red when "Undo" goes as the person reaches it, puts the project first, or
/// stays for good.
#[test]
fn undo_puts_a_project_back_for_a_while() {
    let folder: PathBuf = test_folder("undo");
    let data: PathBuf = folder.join("data");
    let mut program: Program<AppState> = shown_with(Some(data.clone()));
    run(&mut program, 1.0);
    let projects: Vec<PathBuf> = ["a", "b", "c", "d"].into_iter().map(|name| project_in(&folder, name)).collect();
    for (at, project) in projects.iter().enumerate() {
        pick(&mut program, HOME.open_existing, Some(project), 2.0 + at as f64);
    }
    run(&mut program, 0.5);
    let all: Vec<String> = projects.iter().rev().map(|project| project.display().to_string()).collect();
    assert_eq!(recent_rows(&program), all);
    let is_offered = |program: &Program<AppState>| rect(program, HOME.undo_remove).w > Epx::ZERO;
    let x = |program: &mut Program<AppState>, row: usize, t: f64| {
        let button: NodeId = HOME.projects.at(program.ui().rows(HOME.projects)[row]).remove;
        program.tap(button, t);
        frame(program, 1.0 / 60.0);
    };
    let first_box = |program: &Program<AppState>| rect(program, program.ui().rows(HOME.projects)[0]);
    let place: RectEpx = first_box(&program);
    assert!(!is_offered(&program));

    x(&mut program, 1, 10.0);
    assert_eq!((recent_rows(&program), is_offered(&program)), (vec![all[0].clone(), all[2].clone(), all[3].clone()], true));
    assert_eq!(first_box(&program), place, "no box moves");
    program.tap(HOME.undo_remove, 11.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!((recent_rows(&program), is_offered(&program)), (all.clone(), false), "in its place");
    assert_eq!(recent_rows(&shown_with(Some(data.clone()))), all, "and in the settings");

    // Of two it brings back the last.
    x(&mut program, 0, 12.0);
    run(&mut program, UNDO_SHOWS_SEC - 1.0);
    x(&mut program, 2, 13.0);
    run(&mut program, UNDO_SHOWS_SEC - 1.0);
    assert!(is_offered(&program), "its own time");
    let on_it: PointEpx = rect(&program, HOME.undo_remove).center();
    program.hover(on_it);
    run(&mut program, UNDO_SHOWS_SEC);
    assert!(is_offered(&program), "the mouse is on it");
    program.hover(PointEpx { x: Epx(5.0), y: Epx(5.0) });
    assert!(program.with_page(|_: &mut HomePage, host| host.focus(HOME.undo_remove)));
    run(&mut program, UNDO_SHOWS_SEC);
    assert!(is_offered(&program), "the keyboard is on it");
    program.tap(HOME.undo_remove, 14.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(recent_rows(&program), all[1..]);

    program.hover(PointEpx { x: Epx(5.0), y: Epx(5.0) });
    x(&mut program, 0, 15.0);
    run(&mut program, UNDO_SHOWS_SEC + 0.5);
    assert!(!is_offered(&program), "its time is over");
    assert_eq!(recent_rows(&program), all[2..]);
    x(&mut program, 1, 16.0);
    pick(&mut program, HOME.open_existing, Some(&projects[0]), 17.0);
    assert!(!is_offered(&program), "a project opened");
    assert_eq!(recent_rows(&program), [all[3].clone(), all[2].clone()]);
}

/// The recent projects as they are drawn, the mouse over one of them: at
/// `target/pictures/home_projects.png`.
///
/// Ignored unless asked for: it needs a GPU adapter.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn recent_projects_are_drawn_as_boxes() {
    let folder: PathBuf = test_folder("picture");
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    for (at, name) in ["storvald", "Moon Lander", "Scribefu", "a project with a name that is too long", "2048"].into_iter().enumerate() {
        let project: PathBuf = project_in(&folder, name);
        pick(&mut program, HOME.open_existing, Some(&project), 2.0 + at as f64);
    }
    run(&mut program, 0.5);
    let second: RectEpx = rect(&program, program.ui().rows(HOME.projects)[1]);
    program.tap(HOME.projects.at(program.ui().rows(HOME.projects)[4]).remove, 9.0);
    program.hover(second.center());
    run(&mut program, 0.5);
    let picture: Picture = Gpu::new().expect("this test needs a GPU adapter").draw_program(&mut program).expect("Home is drawn");
    let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
    picture.save_png(&Path::new(pictures).join("home_projects.png")).expect("the picture is saved");
    assert!(picture.at(second.x.0 as u32 + 6, second.center().y.0 as u32) != picture.at(second.x.0 as u32 - 5, second.y.0 as u32 - 5), "a box on the stars");
}

/// Storvald's music is a file this build of TurboDot plays.
///
/// Red when the file is replaced by one of a format TurboDot's `sound`
/// feature does not read: the switch would then play nothing.
#[test]
fn storvalds_music_is_a_file_turbodot_plays() {
    assert_eq!(MUSIC.check_playable(), Ok(()));
    assert!(MUSIC.volume > 0.0 && MUSIC.volume <= 1.0);
}

/// Home drawn on a real GPU: dark, with stars in it and the menu's
/// letters. Leaves a picture at `target/pictures/home_page.png` to look
/// at.
///
/// Ignored unless asked for: it needs a GPU adapter. On a machine with
/// one:
///
///     cargo test -p storvald -- --include-ignored
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn home_is_drawn_with_its_stars_and_its_menu() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.5);
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let picture: Picture = gpu.draw_program(&mut program).expect("Home is drawn");
    let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
    picture.save_png(&std::path::Path::new(pictures).join("home_page.png")).expect("the picture is saved");
    // Right of the menu and above the list's words: nothing but stars.
    let (x0, x1, y0, y1): (u32, u32, u32, u32) = (420, picture.width - 20, 120, picture.height - 20);
    let lit: usize = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y)[0] > 0x60).count();
    assert!(lit > 40, "stars show: {lit} bright pixels");
    let title: RectEpx = rect(&program, HOME.title);
    let ink: usize = (title.y.0 as u32..(title.y + title.h).0 as u32).flat_map(|y| (title.x.0 as u32..(title.x + title.w).0 as u32).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) == [0xE3, 0xE6, 0xEC, 0xFF]).count();
    assert!(ink > 100, "the title's letters: {ink}");
}
