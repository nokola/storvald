//! Opens the program's window.

// A release opens no console window beside its own, on any Windows. A debug
// build opens none from Windows 11 24H2 on (`build.rs`), and prints into the
// terminal it was started in.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Returns why the pages or the window could not show.
fn main() -> Result<(), String> {
    let options = my_project::window_options();
    let program = my_project::program(Some(turbodot::app_data_dir(my_project::TITLE)))?;
    turbodot::start(options, program)
}
