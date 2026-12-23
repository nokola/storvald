//! The program, run with no window: a test presses its buttons and reads what
//! it says.

use my_project::ui::home_page::NAMES as HOME;
use my_project::{AppState, WINDOW_SIZE};
use turbodot::{NewVersion, Program, UpdatesAsk};

/// The program after its first frame, with `data_folder` for its files.
fn started(data_folder: Option<std::path::PathBuf>) -> Program<AppState> {
    let mut program: Program<AppState> = my_project::program(data_folder).expect("the pages show");
    program.frame(WINDOW_SIZE, 0.0);
    program
}

#[test]
fn the_button_counts_and_the_next_start_remembers() {
    let folder = std::env::temp_dir().join(format!("my_project_{}", std::process::id()));
    let mut program: Program<AppState> = started(Some(folder.clone()));
    assert_eq!(program.ui().text_of(HOME.presses), Some("Not pressed yet"));
    program.tap(HOME.press, 1.0);
    program.tap(HOME.press, 2.0);
    assert_eq!(program.ui().text_of(HOME.presses), Some("Pressed 2 times"));
    program.quitting();
    assert_eq!(started(Some(folder.clone())).ui().text_of(HOME.presses), Some("Pressed 2 times"));
    let _ = std::fs::remove_dir_all(folder);
}

/// A new version is offered in a line of its own, which is not there before.
#[test]
fn a_new_version_is_offered() {
    let mut program: Program<AppState> = started(None);
    let height = |program: &Program<AppState>| program.ui().layout().expect("laid out").rect(HOME.update_line.root).h.0;
    assert_eq!(height(&program), 0.0);
    program.set_new_version(Some(NewVersion { version: "0.2.0".to_string(), build: 2, changes: Some("- Faster".to_string()) }));
    program.frame(WINDOW_SIZE, 0.1);
    program.frame(WINDOW_SIZE, 0.1);
    assert!(height(&program) > 20.0);
    program.tap(HOME.update_line.update, 3.0);
    assert_eq!(program.take_updates_ask(), Some(UpdatesAsk::Install));
}

/// Draws the page into `target/home_page.png`, for a look:
/// `cargo test -- --ignored`.
#[test]
#[ignore = "needs a graphics card"]
fn picture() {
    let mut program: Program<AppState> = started(None);
    let gpu = turbodot::Gpu::new().expect("a graphics card");
    gpu.draw_program(&mut program).expect("the page is drawn").save_png(std::path::Path::new("target/home_page.png")).expect("the picture is saved");
}
