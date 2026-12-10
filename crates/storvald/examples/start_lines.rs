//! Storvald's window, with TurboDot's start lines printed to stderr.
//!
//! Needed by `scripts/start-times.ps1`, which times a start from outside:
//! `storvald.exe` sets no logger, so its start lines (`TURBODOT_BOOT
//! window at 28 ms`) are printed nowhere.
//!
//! Same pages and same window as `storvald.exe`; follows no page file.
//!
//! Build: `cargo build -p storvald --release --example start_lines`.

use storvald::AppState;
use turbodot::{Program, StartOptions};

/// Prints TurboDot's own lines (`TURBODOT_…`) to stderr, drops the rest.
struct StartLines;

impl log::Log for StartLines {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        let line: String = record.args().to_string();
        if line.starts_with("TURBODOT") {
            eprintln!("{line}");
        }
    }

    fn flush(&self) {}
}

fn main() {
    // First line of `main`: the script reads from it how long the
    // operating system took to load the program.
    eprintln!("START_LINES main");
    log::set_logger(&StartLines).expect("no logger set before this one");
    log::set_max_level(log::LevelFilter::Info);
    let program: Program<AppState> = storvald::program(false).expect("Storvald's pages");
    turbodot::start(StartOptions::window("Storvald", storvald::WINDOW_SIZE_EPX), program).expect("a window");
}
