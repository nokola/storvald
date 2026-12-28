//! A board behind the pages, on TurboDot: one backdrop page, which a page
//! says it is drawn on with `backdrop` in its own file.
//!
//! - `board_page`: the backdrop page. It is outside the back stack. The
//!   program draws it once, still, under a page whose file says
//!   `backdrop`.
//! - `home_page`: first page, on the board (`page { backdrop  View … }`).
//!   It hears the board's signal while it is on top of the board
//!   (`backdrop page="board_page.gogo", on:marked=boardMarked`).
//! - `tools_page`: fullscreen list. It covers the board.
//! - `pen_page`: opened from the list, on the board again. The list is
//!   not drawn under it, and comes back when it leaves.
//! - `help_page`: overlay page. It shows the page that opened it.
//! - `split_page`: opened from the list, on the board, which shows in
//!   one box of the page only (`backdrop in=boardBox`). A second board,
//!   a child page, fills the other box.
//!
//! The back stack is only what the user walks: home, tools, pen.
//!
//! Run it with `cargo run --example backdrop`.

mod board_page;
mod help_page;
mod home_page;
mod pen_page;
mod split_page;
mod tools_page;

#[cfg(test)]
mod tests;

turbodot::built_pages!();

use home_page::HomePage;
use turbodot::{Program, StartOptions};
use turbodot::gogo::SizeEpx;

/// Program-wide state. A page reaches it as `host.app`.
#[derive(Default)]
pub struct AppState {
    /// Count of presses of the board's own button.
    pub mark_presses: u32,
    /// The page that heard each press of the board's button, in order:
    /// `"home"`, `"pen"`.
    pub heard_marks: Vec<&'static str>,
}

/// Program's state has no calls of its own: its pages do all the work.
impl turbodot::App for AppState {}

/// Opens window on the home page, stays until window is closed. Debug
/// build: the pages follow their `.gogo` files.
///
/// Needed so `src/main.rs` and `examples/backdrop.rs` open one and the same
/// program.
///
/// Returns why page or window could not show.
pub fn run_in_window() -> Result<(), String> {
    let mut program: Program<AppState> = Program::new(&ui::BUILT, AppState::default(), HomePage)?;
    program.follow_page_files();
    turbodot::start(StartOptions::window("Backdrop", SizeEpx::new(640.0, 400.0)), program)
}
