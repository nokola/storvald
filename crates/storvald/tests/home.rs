//! Storvald's first page, Home, run with no window: its menu, its
//! buttons' looks, its stars, its folder buttons and recent projects,
//! and the way to the skills page and back.

use std::path::{Path, PathBuf};

use storvald::home_page::{GONE_NOTE, HomePage, MUSIC, NEW_APP_TITLE, NEW_GAME_TITLE, OPEN_EXISTING_TITLE, OPENED_NOTE, STAR_COUNT};
use storvald::settings::Settings;
use storvald::skills_page::SkillsPage;
use storvald::ui::{home_page, skills_page};
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, NodeId, Phase, PointEpx, RectEpx, prop};
use turbodot::prelude::ItemKey;
use turbodot::{Gpu, Picture, PlatformAsk, Program, SoundAsk};

/// Nodes of Home.
const HOME: home_page::Names = home_page::NAMES;
/// Nodes of skills page.
const SKILLS: skills_page::Names = skills_page::NAMES;

/// The menu's four buttons, top to bottom.
const BUTTONS: [NodeId; 4] = [HOME.new_game, HOME.new_app, HOME.open_existing, HOME.system_skills];

/// The plate each of `BUTTONS` shows, in the same order.
const PLATES: [NodeId; 4] = [HOME.new_game_look.plate, HOME.new_app_look.plate, HOME.open_existing_look.plate, HOME.system_skills_look.plate];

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

/// As `shown`, with its settings read from `settings_file` and kept
/// there.
fn shown_with(settings_file: Option<PathBuf>) -> Program<AppState> {
    let mut program: Program<AppState> = storvald::program(Start { settings_file, ..Start::default() }).expect("the pages can be shown");
    frame(&mut program, 0.0);
    program
}

/// A folder of one test's own in the system's temporary folder, empty.
fn test_folder(name: &str) -> PathBuf {
    let folder: PathBuf = std::env::temp_dir().join(format!("storvald_home_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the temporary folder can be written");
    folder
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

/// Color the plate `plate` of a menu button is drawn in now.
fn plate_color(program: &Program<AppState>, plate: NodeId) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    program.ui().kept.look().get(&program.ui().page, plate, prop::COLOR)
}

/// The program opens on Home: its title, its four buttons one under the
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

/// The menu's buttons come in one after the other: a little after the
/// start the first is more solid than the last, which has barely begun,
/// and a second later each is solid and the anim has ended.
///
/// Red with no `on:show` on the page's root, or with `stagger_by=0`.
/// Where a button is on its way is not read here: the picture test
/// shows it.
#[test]
fn the_menus_buttons_come_in_one_after_the_other() {
    let mut program: Program<AppState> = shown();
    let opacity = |program: &Program<AppState>, button: NodeId| -> f32 { program.ui().kept.look().get(&program.ui().page, button, prop::OPACITY).unwrap_or(1.0) };
    run(&mut program, 0.15);
    let (first, last): (NodeId, NodeId) = (BUTTONS[0], BUTTONS[3]);
    assert!(program.ui().runtime.is_playing(home_page::Anim::MenuIn));
    assert!(opacity(&program, first) > opacity(&program, last), "the first is more solid: {} and {}", opacity(&program, first), opacity(&program, last));
    assert!(opacity(&program, last) < 0.5, "the last has barely begun: {}", opacity(&program, last));
    run(&mut program, 1.0);
    for button in BUTTONS {
        // The last button's anim ends a float's last digit short of 1.
        assert!(opacity(&program, button) > 0.999, "solid: {}", opacity(&program, button));
    }
    assert!(!program.ui().runtime.is_playing(home_page::Anim::MenuIn), "the anim has ended");
}

/// A menu button has three looks: as it lies, under the mouse, and
/// pressed. Each is whole in the frame after the mouse came, pressed
/// or left: no blend from one to the next.
///
/// Needed because a mouse that runs down the menu is over a button
/// for a few frames: a look that blends in is never whole, and the
/// menu reads as slow.
///
/// Red when its look (`MenuButtonLook`) loses `when hovered` or `when
/// held`, or gets a `transition`.
#[test]
fn a_menu_button_looks_hovered_under_the_mouse_and_pressed_under_a_press() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    let plate: NodeId = HOME.new_app_look.plate;
    let at: RectEpx = rect(&program, HOME.new_app);
    let middle: PointEpx = PointEpx { x: at.x + at.w * 0.5, y: at.y + at.h * 0.5 };
    let lying: Option<Color_Straight_Srgb_4xU8_RGBA> = plate_color(&program, plate);

    let one_frame: f32 = 1.0 / 60.0;
    program.hover(middle);
    run(&mut program, one_frame);
    let hovered: Option<Color_Straight_Srgb_4xU8_RGBA> = plate_color(&program, plate);
    assert_ne!(hovered, lying, "under the mouse, one frame after it came");
    run(&mut program, 0.5);
    assert_eq!(plate_color(&program, plate), hovered, "that frame's look was the whole look");

    program.touch(Phase::Down, middle, 2.0);
    run(&mut program, one_frame);
    let pressed: Option<Color_Straight_Srgb_4xU8_RGBA> = plate_color(&program, plate);
    assert_ne!(pressed, hovered, "pressed, one frame after the press");
    assert_ne!(pressed, lying);
    run(&mut program, 0.5);
    assert_eq!(plate_color(&program, plate), pressed, "that frame's look was the whole look");

    // The mouse lets go and moves off the menu: the plate lies as it
    // did, in one frame.
    program.touch(Phase::Up, middle, 3.0);
    program.hover(PointEpx { x: at.x + at.w + turbodot::gogo::Epx(200.0), y: middle.y });
    run(&mut program, one_frame);
    assert_eq!(plate_color(&program, plate), lying, "as it lay, one frame after the mouse left");
}

/// The menu's buttons lie against each other, so a mouse that crosses
/// the menu is over one of them all the way: from the first button's
/// top to the last one's bottom, at every height, one plate shows its
/// hovered look. The plates themselves are 14 apart, where they were
/// before the buttons took the room between them.
///
/// Needed because a mouse that moves fast over buttons with room between
/// them lights none up while it is over that room, and the menu reads
/// as slow.
///
/// Red when a button's box is as tall as its plate (`MenuButton`'s
/// `height=` at 52), or when the buttons get a `spacing=`.
#[test]
fn the_mouse_is_over_a_menu_button_all_the_way_down_the_menu() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    let boxes: Vec<RectEpx> = BUTTONS.iter().map(|button| rect(&program, *button)).collect();
    let plates: Vec<RectEpx> = PLATES.iter().map(|plate| rect(&program, *plate)).collect();
    for pair in boxes.windows(2) {
        assert_eq!(pair[1].y, pair[0].y + pair[0].h, "each button starts where the one above ends: {boxes:?}");
    }
    assert_eq!(plates.iter().map(|plate| (plate.x.0, plate.y.0, plate.w.0, plate.h.0)).collect::<Vec<_>>(), [(48.0, 142.0, 264.0, 52.0), (48.0, 208.0, 264.0, 52.0), (48.0, 274.0, 264.0, 52.0), (48.0, 340.0, 264.0, 52.0)], "the plates are where they were");

    let lying: Option<Color_Straight_Srgb_4xU8_RGBA> = plate_color(&program, PLATES[0]);
    let (top, bottom): (f32, f32) = (boxes[0].y.0, boxes[3].y.0 + boxes[3].h.0);
    let mut y: f32 = top + 0.5;
    while y < bottom {
        program.hover(PointEpx { x: boxes[0].x + boxes[0].w * 0.5, y: turbodot::gogo::Epx(y) });
        run(&mut program, 0.2);
        let lit: Vec<usize> = (0..4).filter(|at| plate_color(&program, PLATES[*at]) != lying).collect();
        let under: usize = boxes.iter().position(|a_box| y < a_box.y.0 + a_box.h.0).expect("y is above the last button's bottom");
        assert_eq!(lit, [under], "at y {y}: the one button the mouse is over is lit");
        y += 1.0;
    }

    // In the room between two plates, half of it is the upper
    // button's and half the lower one's; a press there presses it.
    let between: PointEpx = PointEpx { x: boxes[0].x + boxes[0].w * 0.5, y: plates[0].y + plates[0].h + turbodot::gogo::Epx(3.0) };
    program.hover(between);
    run(&mut program, 0.2);
    let hovered: Option<Color_Straight_Srgb_4xU8_RGBA> = plate_color(&program, PLATES[0]);
    program.touch(Phase::Down, between, 9.0);
    run(&mut program, 0.2);
    assert!(plate_color(&program, PLATES[0]) != hovered && plate_color(&program, PLATES[0]) != lying, "pressed 3 under the first plate: the first button is held");
    assert_eq!(plate_color(&program, PLATES[1]), lying);
}

/// "System Skills" opens the skills page over Home; its Back button
/// returns to Home.
#[test]
fn system_skills_opens_the_skills_page_and_back_returns_home() {
    let mut program: Program<AppState> = shown();
    program.tap(HOME.system_skills, 1.0);
    assert_eq!(program.depth(), 2);
    assert!(program.page::<SkillsPage>().is_some());
    run(&mut program, 1.0);
    assert_eq!(program.drawn_page_count(), 1, "the skills page covers Home");

    program.tap(SKILLS.back_button, 3.0);
    assert_eq!(program.depth(), 1);
    assert!(program.page::<HomePage>().is_some());
}

/// The stars fly while Home is in view, and the program asks for frames
/// for them. Under the skills page they stand still and ask for none.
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

    program.tap(HOME.system_skills, 3.0);
    run(&mut program, 1.0);
    let covered: Vec<(f32, f32, f32)> = places_under(&mut program);
    assert!(!frame(&mut program, 0.1), "no frame is asked for stars nobody sees");
    assert_eq!(places_under(&mut program), covered, "the stars stand still");
}

/// Each folder button asks the device for a folder, with a title that
/// says what the folder is for. Nothing else happens until the answer.
///
/// Red when a button's handler asks for nothing.
#[test]
fn each_folder_button_asks_the_device_for_a_folder() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    for (at, (button, title)) in [(HOME.new_game, NEW_GAME_TITLE), (HOME.new_app, NEW_APP_TITLE), (HOME.open_existing, OPEN_EXISTING_TITLE)].into_iter().enumerate() {
        program.tap(button, 2.0 + at as f64);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { title: title.to_string() }));
        assert_eq!(program.take_platform_ask(), None, "one ask a press");
        assert!(program.is_waiting_for_path(), "Home waits for the answer");
        assert!(program.folder_picked(None), "the dialog closed with no folder");
        assert_eq!(recent_rows(&program), Vec::<String>::new(), "nothing changes");
        assert_eq!(program.ui().text_of(HOME.note), Some(""));
    }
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
    let mut program: Program<AppState> = shown_with(Some(settings_file.clone()));
    run(&mut program, 1.0);

    pick(&mut program, HOME.new_game, Some(&lander), 2.0);
    assert_eq!(recent_rows(&program), [lander.display().to_string()]);
    assert_eq!(rect(&program, HOME.no_recent).w.0, 0.0, "the list no longer says it is empty");
    assert_eq!(program.ui().text_of(HOME.note), Some(format!("Moon Lander {OPENED_NOTE}").as_str()));
    pick(&mut program, HOME.open_existing, Some(&notes), 3.0);
    assert_eq!(recent_rows(&program), [notes.display().to_string(), lander.display().to_string()], "the last one opened is first");
    pick(&mut program, HOME.new_app, Some(&lander), 4.0);
    assert_eq!(recent_rows(&program), [lander.display().to_string(), notes.display().to_string()], "each project once");
    assert_eq!(Settings::read(&settings_file).recent_projects, [lander.clone(), notes.clone()]);

    let next_start: Program<AppState> = shown_with(Some(settings_file));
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
    let mut program: Program<AppState> = shown_with(Some(settings_file.clone()));
    assert_eq!(program.take_sound_ask(), None, "a first start plays nothing");
    assert_eq!(program.music(), None);
    run(&mut program, 1.0);
    let off_at: RectEpx = rect(&program, HOME.music.thumb);

    program.tap(HOME.music.root, 6.0);
    run(&mut program, 0.5);
    assert!(home(&program).is_music_on, "a tap turns the switch on");
    assert_eq!(program.take_sound_ask(), Some(SoundAsk::PlayMusic(MUSIC)));
    assert_eq!(program.take_sound_ask(), None, "one ask a flip");
    assert_eq!(program.music(), Some(MUSIC));
    assert_eq!(program.ui().text_of(HOME.note), Some(""));
    assert!(Settings::read(&settings_file).is_music_on);
    let on_at: RectEpx = rect(&program, HOME.music.thumb);
    assert!(off_at.x < on_at.x, "the plate slid to the second side: {off_at:?}, {on_at:?}");

    let mut next_start: Program<AppState> = shown_with(Some(settings_file.clone()));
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
    let ink: usize = (title.y.0 as u32..(title.y + title.h).0 as u32).flat_map(|y| (title.x.0 as u32..(title.x + title.w).0 as u32).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) == [0xE8, 0xE8, 0xEC, 0xFF]).count();
    assert!(ink > 100, "the title's letters: {ink}");
}
