//! The `storvald` command.
//!
//! Storvald is in development (<https://github.com/nokola/storvald>). A
//! bare `storvald` opens its window as it was left: a first start on Home,
//! the first of its tabs. `storvald session-notes <folder>` is for Claude
//! Code, which runs it at the start of a session.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use storvald::call::Call;
use storvald::programs::OsPrograms;
use storvald::{AppState, Start};
use turbodot::StartOptions;
use turbodot::hooks::{Cx, GpuStartCx, GpuStartHooks, Hooks, Waker};

/// What the command says when asked for help or for its version.
const NOTE: &str = concat!("storvald ", env!("CARGO_PKG_VERSION"), ": in development. A bare `storvald` opens its window: a Home menu, and a tab for each open project.\nhttps://github.com/nokola/storvald");

/// Keeps the window's waker in the program's state.
///
/// Needed by the threads that follow Claude Code's sessions, hear a chat or
/// read a terminal: the window waits with no frame until one of them has news.
struct KeepWaker;

impl Hooks<AppState> for KeepWaker {
    type GpuStart = KeepWaker;

    fn gpu_start(&mut self) -> KeepWaker {
        KeepWaker
    }

    fn started(&mut self, cx: &mut Cx<'_, AppState>) {
        let waker: Waker = cx.waker();
        cx.program.app_mut().wake = Some(Arc::new(move || waker.wake()));
    }
}

impl GpuStartHooks for KeepWaker {
    type Parts = ();

    fn build_parts(&mut self, _gpu: &GpuStartCx<'_>) {}
}

/// Opens the window as it was left, on Home at a first start, and stays
/// until it is closed.
///
/// The program works in Storvald's own folder from here on. Needed because
/// Windows looks in the folder a program works in for a library it did not
/// find beside it, `conpty.dll` of a terminal among them: opened from a
/// project's folder, Storvald would run a file of that name there. Windows
/// also deletes no folder a program works in.
///
/// Returns why pages or window could not show.
fn window() -> Result<(), String> {
    let data_folder: PathBuf = storvald::settings::data_folder();
    // An error: the folder cannot be made or used, which its first write
    // says.
    let _ = std::fs::create_dir_all(&data_folder).and_then(|()| std::env::set_current_dir(&data_folder));
    let start: Start = Start { does_follow_page_files: true, data_folder: Some(data_folder), claude_folder: storvald::settings::claude_folder(), programs: Some(Arc::new(OsPrograms::default())), longest_wait: None };
    let options: StartOptions = StartOptions { remembers_window: true, ..StartOptions::window(storvald::TITLE, storvald::WINDOW_SIZE_EPX) };
    turbodot::start_with_hooks(options, storvald::program(start)?, KeepWaker)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match Call::parse(&args) {
        Call::Note => {
            println!("{NOTE}");
            ExitCode::SUCCESS
        }
        Call::SessionNotes(folder) => {
            println!("{}", storvald::sessions::notes_for_claude(&folder));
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
