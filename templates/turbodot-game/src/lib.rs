//! My Project: what it is, in one sentence.
//!
//! - `game`: the rules, with nothing drawn.
//! - `game_page`: the page it is played on.
//! - `kept`: what the program keeps between runs.
//! - `updates`: the program's new versions.
//!
//! A page is a `.gogo` file in `ui/` and a Rust file of the same name here.

pub mod game;
pub mod game_page;
pub mod kept;
pub mod updates;

turbodot::built_pages!();

use std::path::PathBuf;

use turbodot::prelude::*;
use turbodot::{AppHost, Program, StartOptions};

use game_page::GamePage;
use kept::Kept;

/// The window's title, and the name of the folder the program keeps its files
/// in.
pub const TITLE: &str = "My Project";

/// The window's size at the first start.
pub const WINDOW_SIZE: SizeEpx = SizeEpx::new(960.0, 640.0);

/// What belongs to the whole program and to no page. Every page reaches it as
/// `host.app`.
#[derive(Default)]
pub struct AppState {
    pub kept: Kept,
    /// The folder `kept` is in. `None`: nothing is kept, as in a test.
    data_folder: Option<PathBuf>,
}

impl turbodot::App for AppState {
    /// Needed beside `quitting`: a phone ends a program nobody looks at with
    /// no other call.
    fn focus_lost(host: &mut AppHost<'_, AppState>) {
        host.app.write();
    }

    fn quitting(host: &mut AppHost<'_, AppState>) {
        host.app.write();
    }
}

impl AppState {
    fn write(&self) {
        if let Some(folder) = &self.data_folder
            && let Err(why) = self.kept.write(folder)
        {
            log::warn!("nothing is kept for the next start: {why}");
        }
    }
}

/// The program on its first page, with no window: `main` shows it in one, a
/// test plays it. `data_folder`: where it keeps its files.
///
/// Returns why the pages could not show.
pub fn program(data_folder: Option<PathBuf>) -> Result<Program<AppState>, String> {
    let kept: Kept = data_folder.as_deref().map(Kept::read).unwrap_or_default();
    Program::following_page_files(&ui::BUILT, AppState { kept, data_folder }, GamePage::default())
}

/// How the window opens.
pub fn window_options() -> StartOptions {
    StartOptions { remembers_window: true, updates_from: updates::release(), ..StartOptions::window(TITLE, WINDOW_SIZE) }
}
