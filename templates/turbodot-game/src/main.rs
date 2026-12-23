//! Opens the program's window.

// A release opens no console window beside its own on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Returns why the pages or the window could not show.
fn main() -> Result<(), String> {
    let options = my_project::window_options();
    let program = my_project::program(Some(turbodot::app_data_dir(my_project::TITLE)))?;
    turbodot::start(options, program)
}
