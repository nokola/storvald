//! The game, run with no window: a test plays it and reads what it says.

use my_project::game_page::GamePage;
use my_project::ui::game_page::NAMES as GAME;
use my_project::{AppState, WINDOW_SIZE};
use turbodot::gogo::{Phase, PointEpx, RectEpx};
use turbodot::{NewVersion, Program, UpdatesAsk};

/// The program after its first frame, with `data_folder` for its files.
fn started(data_folder: Option<std::path::PathBuf>) -> Program<AppState> {
    let mut program: Program<AppState> = my_project::program(data_folder).expect("the pages show");
    program.frame(WINDOW_SIZE, 0.0);
    program
}

fn play(program: &mut Program<AppState>, seconds: u32) {
    for _ in 0..seconds * 60 {
        program.frame(WINDOW_SIZE, 1.0 / 60.0);
    }
}

fn game(program: &Program<AppState>) -> &my_project::game::Game {
    &program.page::<GamePage>().expect("the page shows").game
}

/// Nobody steers: the game ends, "Play again" begins another, and the next
/// start remembers the best one.
#[test]
fn a_game_ends_and_begins_again() {
    let folder = std::env::temp_dir().join(format!("my_project_{}", std::process::id()));
    let mut program: Program<AppState> = started(Some(folder.clone()));
    play(&mut program, 40);
    assert!(game(&program).is_over());
    let caught: u32 = game(&program).caught;
    program.tap(GAME.play_again, 60.0);
    assert!(!game(&program).is_over());
    program.quitting();
    assert_eq!(started(Some(folder.clone())).ui().text_of(GAME.best), Some(format!("Best {caught}").as_str()));
    let _ = std::fs::remove_dir_all(folder);
}

/// The ship flies where the finger is.
#[test]
fn a_finger_steers_the_ship() {
    let mut program: Program<AppState> = started(None);
    let field: RectEpx = program.ui().layout().expect("laid out").rect(GAME.field);
    program.touch(Phase::Down, PointEpx { x: field.x + field.w * 0.25, y: field.center().y }, 1.0);
    program.frame(WINDOW_SIZE, 0.0);
    assert!((game(&program).ship_x - 0.25).abs() < 0.01, "{}", game(&program).ship_x);
}

/// A new version is offered in a line of its own, which is not there before.
#[test]
fn a_new_version_is_offered() {
    let mut program: Program<AppState> = started(None);
    let height = |program: &Program<AppState>| program.ui().layout().expect("laid out").rect(GAME.update_line.root).h.0;
    assert_eq!(height(&program), 0.0);
    program.set_new_version(Some(NewVersion { version: "0.2.0".to_string(), build: 2, changes: Some("- Faster".to_string()) }));
    program.frame(WINDOW_SIZE, 0.1);
    program.frame(WINDOW_SIZE, 0.1);
    assert!(height(&program) > 20.0);
    program.tap(GAME.update_line.update, 3.0);
    assert_eq!(program.take_updates_ask(), Some(UpdatesAsk::Install));
}

/// Draws the page into `target/game_page.png`, for a look:
/// `cargo test -- --ignored`.
#[test]
#[ignore = "needs a graphics card"]
fn picture() {
    let mut program: Program<AppState> = started(None);
    play(&mut program, 2);
    let gpu = turbodot::Gpu::new().expect("a graphics card");
    gpu.draw_program(&mut program).expect("the page is drawn").save_png(std::path::Path::new("target/game_page.png")).expect("the picture is saved");
}
