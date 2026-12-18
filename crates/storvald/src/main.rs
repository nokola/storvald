//! The `storvald` command.
//!
//! Storvald is in development (<https://github.com/nokola/storvald>). A
//! bare `storvald` opens its window as it was left: a first start on Home,
//! the first of its tabs. It has no other command yet.

use std::process::ExitCode;

use storvald::Start;
use storvald::call::Call;
use turbodot::StartOptions;

/// What the command says when asked for help or for its version.
const NOTE: &str = concat!("storvald ", env!("CARGO_PKG_VERSION"), ": in development. A bare `storvald` opens a window with its Home menu and the system skills it carries.\nhttps://github.com/nokola/storvald");

/// Opens the window as it was left, on Home at a first start, and stays
/// until it is closed.
///
/// Returns why pages or window could not show.
fn window() -> Result<(), String> {
    let start: Start = Start { does_follow_page_files: true, data_folder: Some(storvald::settings::data_folder()), claude_folder: storvald::settings::claude_folder() };
    let options: StartOptions = StartOptions { remembers_window: true, ..StartOptions::window(storvald::TITLE, storvald::WINDOW_SIZE_EPX) };
    turbodot::start(options, storvald::program(start)?)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match Call::parse(&args) {
        Call::Note => {
            println!("{NOTE}");
            ExitCode::SUCCESS
        }
        Call::Unknown(asked) => {
            eprintln!("{NOTE}");
            eprintln!("storvald: `{asked}` is not a command yet");
            ExitCode::from(2)
        }
        Call::Window => match window() {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("storvald: the window cannot be shown: {why}");
                ExitCode::FAILURE
            }
        },
    }
}
