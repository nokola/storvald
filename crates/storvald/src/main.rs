//! The `storvald` command.
//!
//! Storvald is in development (<https://github.com/nokola/storvald>). A
//! bare `storvald` opens its window as it was left: a first start on Home,
//! the first of its tabs. `storvald session-notes <folder>` is for Claude
//! Code, which runs it at the start of a session, and `storvald check-pages`
//! and `storvald draw-page <file.gogo>` for an AI agent that is asked to look
//! at a page (`page_commands`). `storvald live <words>` asks a program that
//! runs live, and `storvald live test` runs its tests
//! (`live_program::ask_live`). `storvald key-folder` says where the person
//! keeps their signing keys (`key_folder`). `storvald self-check` and
//! `storvald --data-folder <folder>` are for Storvald itself, when it updates
//! (`update`), and `storvald keeper <folder>` runs the programs of its
//! terminals and chats (`keeper`).
//!
//! To run a project live, Storvald starts itself: `storvald rinko run`. Rinko
//! stays a process of its own that way: Storvald goes on when it crashes, and
//! the system has its memory back at its end.

use std::path::PathBuf;
use std::process::ExitCode;

use storvald::call::Call;
use storvald::{Start, WindowHooks};
use turbodot::StartOptions;

/// What the command says when asked for help or for its version.
const NOTE: &str = concat!("storvald ", env!("CARGO_PKG_VERSION"), ": in development. A bare `storvald` opens its window: a Home menu, and a tab for each open project.\nstorvald check-pages [<file or folder>…] lists the mistakes of .gogo pages\nstorvald draw-page <file.gogo> draws one into a picture\nstorvald live \"<words>\" asks the program that runs live in this folder: status, page, press <name>, …\nstorvald live test [<part of a name>] runs its tests\nstorvald key-folder [<folder>] says where your signing keys are kept, or keeps another\nhttps://github.com/nokola/storvald");

#[cfg(feature = "rinko")]
#[global_allocator]
static MEMORY: rinko::memory::Memory = rinko::memory::Memory;

/// This program, when it has Rinko in it (`live_program::find_rinko`).
fn own_rinko() -> Option<PathBuf> {
    if cfg!(feature = "rinko") { std::env::current_exe().ok() } else { None }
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
    let start: Start = Start::on_this_pc(data_folder.clone(), turbodot::live_data_dir().is_some(), own_rinko());
    let options: StartOptions = StartOptions { remembers_window: true, data_folder: Some(data_folder), ..StartOptions::window(storvald::TITLE, storvald::WINDOW_SIZE_EPX) };
    turbodot::start_with_hooks(options, storvald::program(start)?, WindowHooks)
}

fn main() -> ExitCode {
    // First: cargo starts this program once for each crate.
    #[cfg(feature = "rinko")]
    if let Some(code) = rinko::program::skip_checks() {
        return code;
    }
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
        Call::CheckPages(places) => match std::env::current_dir().map_err(|why| why.to_string()).and_then(|works_in| storvald::page_commands::check(&places, &works_in)) {
            Ok((said, is_fine)) => {
                println!("{said}");
                if is_fine { ExitCode::SUCCESS } else { ExitCode::FAILURE }
            }
            Err(why) => {
                eprintln!("storvald: {why}");
                ExitCode::from(2)
            }
        },
        Call::DrawPage(page) => match std::env::current_dir().map_err(|why| why.to_string()).and_then(|works_in| storvald::page_commands::draw(&page, &works_in)) {
            Ok(said) => {
                println!("{said}");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Call::Live(words) => match storvald::live_program::ask_live(&words, own_rinko().as_deref()) {
            Ok(answered) => {
                print!("{}", answered.said);
                eprint!("{}", answered.trouble);
                if answered.is_done { ExitCode::SUCCESS } else { ExitCode::FAILURE }
            }
            Err(why) => {
                eprintln!("{why}");
                ExitCode::from(2)
            }
        },
        Call::KeyFolder(folder) => match storvald::key_folder::answer(&storvald::settings::data_folder(), folder.as_deref()) {
            Ok(said) => {
                println!("{said}");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Call::Misused(why) => {
            eprintln!("storvald: {why}");
            ExitCode::from(2)
        }
        Call::Keeper(data_folder) => {
            // As the window does (`window`): no library is looked for in a
            // project's folder.
            let _ = std::env::set_current_dir(&data_folder);
            match storvald::keeper::run(&data_folder) {
                Ok(()) => ExitCode::SUCCESS,
                Err(why) => {
                    eprintln!("storvald: the keeper did not start: {why}");
                    ExitCode::FAILURE
                }
            }
        }
        Call::SelfCheck => match storvald::self_check() {
            Ok(line) => {
                println!("{line}");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("storvald: the pages cannot be shown: {why}");
                ExitCode::FAILURE
            }
        },
        #[cfg(feature = "rinko")]
        Call::Rinko => rinko::program::start(&args),
        #[cfg(not(feature = "rinko"))]
        Call::Rinko => {
            eprintln!("{}", storvald::live_program::no_rinko("run your app live"));
            ExitCode::from(2)
        }
        Call::Unknown(asked) => {
            eprintln!("{NOTE}");
            eprintln!("storvald: `{asked}` is not a command yet");
            ExitCode::from(2)
        }
        Call::Window => match window() {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("storvald: {why}");
                ExitCode::FAILURE
            }
        },
    }
}
