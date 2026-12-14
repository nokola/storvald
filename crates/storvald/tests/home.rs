//! Storvald's first page, Home, run with no window: its menu, its
//! buttons' looks, its stars, and the way to the skills page and back.

use storvald::home_page::{FOLDERS_NOTE, HomePage, MUSIC_NOTE, STAR_COUNT};
use storvald::skills_page::SkillsPage;
use storvald::ui::{home_page, skills_page};
use storvald::{AppState, WINDOW_SIZE_EPX};
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, NodeId, Phase, PointEpx, RectEpx, prop};
use turbodot::{Gpu, Picture, Program};

/// Nodes of Home.
const HOME: home_page::Names = home_page::NAMES;
/// Nodes of skills page.
const SKILLS: skills_page::Names = skills_page::NAMES;

/// The menu's four buttons, top to bottom.
const BUTTONS: [NodeId; 4] = [HOME.new_game, HOME.new_app, HOME.open_existing, HOME.system_skills];

/// One frame at size window opens at, `dt` seconds after last.
///
/// Returns whether the program asks for another frame.
fn frame(program: &mut Program<AppState>, dt: f32) -> bool {
    program.frame(WINDOW_SIZE_EPX, dt)
}

/// Program after its first frame, on Home.
fn shown() -> Program<AppState> {
    let mut program: Program<AppState> = storvald::program(false).expect("the pages can be shown");
    frame(&mut program, 0.0);
    program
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

fn background(program: &Program<AppState>, node: NodeId) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    program.ui().kept.look().get(&program.ui().page, node, prop::BACKGROUND)
}

/// The program opens on Home: its title, its four buttons one under the
/// other at the left, the switch off, and no recent project.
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
    assert!(!program.ui().kept.look().gone(&program.ui().page, HOME.no_recent), "an empty list says so");
    assert!(!home(&program).is_music_on);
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
/// pressed.
///
/// Red when its style loses `when hovered` or `when held`.
#[test]
fn a_menu_button_looks_hovered_under_the_mouse_and_pressed_under_a_press() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    let button: NodeId = HOME.new_app;
    let at: RectEpx = rect(&program, button);
    let middle: PointEpx = PointEpx { x: at.x + at.w * 0.5, y: at.y + at.h * 0.5 };
    let lying: Option<Color_Straight_Srgb_4xU8_RGBA> = background(&program, button);

    program.hover(middle);
    run(&mut program, 0.5);
    let hovered: Option<Color_Straight_Srgb_4xU8_RGBA> = background(&program, button);
    assert_ne!(hovered, lying, "under the mouse");

    program.touch(Phase::Down, middle, 2.0);
    run(&mut program, 0.5);
    let pressed: Option<Color_Straight_Srgb_4xU8_RGBA> = background(&program, button);
    assert_ne!(pressed, hovered, "pressed");
    assert_ne!(pressed, lying);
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

/// The three folder buttons say that Storvald cannot make or open a
/// folder yet; the music switch keeps its side and says there is no
/// music yet.
#[test]
fn the_folder_buttons_and_the_music_switch_say_what_is_not_there_yet() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 1.0);
    assert_eq!(program.ui().text_of(HOME.note), Some(""));
    for (at, button) in [HOME.new_game, HOME.new_app, HOME.open_existing].into_iter().enumerate() {
        program.ui_mut().set_text(HOME.note, "");
        program.tap(button, 2.0 + at as f64);
        assert_eq!(program.ui().text_of(HOME.note), Some(FOLDERS_NOTE));
    }
    program.tap(HOME.music.root, 6.0);
    run(&mut program, 0.5);
    assert!(home(&program).is_music_on, "a tap turns the switch on");
    assert_eq!(program.ui().text_of(HOME.note), Some(MUSIC_NOTE));
    program.tap(HOME.music.root, 8.0);
    run(&mut program, 0.5);
    assert!(!home(&program).is_music_on, "and the next one off");
    assert_eq!(program.ui().text_of(HOME.note), Some(""));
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
