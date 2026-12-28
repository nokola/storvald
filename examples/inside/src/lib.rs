//! Other TurboDot programs inside this one's window: a list of two at the
//! left, the chosen one running at the right, a resize bar between.
//!
//! Each program is a process of its own, built the normal way: it opens a
//! window when it is started by itself. "Own window" moves the running program
//! into one, and back.
//!
//! - `programs_page`: the page. `GuestBox` does the work: it starts a program,
//!   shows its picture and hands it the mouse and the keys.
//!
//! Run it with
//!
//! ```text
//! cargo build -p turbodot-example-notes -p turbodot-example-world
//! cargo run --example inside
//! ```

mod programs_page;

turbodot::built_pages!();

use programs_page::ProgramsPage;
use turbodot::gogo::SizeEpx;
use turbodot::{Program, StartOptions};

/// Opens window on the page, stays until window is closed. Debug build: the
/// page follows its `.gogo` file.
///
/// Needed so `src/main.rs` and `examples/inside.rs` open one and the same
/// program.
///
/// Returns why page or window could not show.
pub fn run_in_window() -> Result<(), String> {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), ProgramsPage::new())?;
    program.follow_page_files();
    turbodot::start(StartOptions::window("Programs", SizeEpx::new(1100.0, 700.0)), program)
}
