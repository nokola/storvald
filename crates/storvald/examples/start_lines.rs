//! Storvald's window, with TurboDot's start lines printed to stderr.
//!
//! Needed by `scripts/start-times.ps1`, which times a start from outside:
//! `storvald.exe` sets no logger, so its start lines (`TURBODOT_BOOT
//! window at 28 ms`) are printed nowhere.
//!
//! Same pages and same window as `storvald.exe`; follows no page file.
//! `--draw-with gpu` starts it with the GPU alone, `--draw-with
//! cpu-then-gpu` with the CPU drawing first (`turbodot::DrawWith`).
//! `--as-left` opens it as `storvald.exe` does, as the last run was left, its
//! terminals too, and keeps how this one is left: give the process an app data folder of
//! its own (`LOCALAPPDATA` on Windows), or it is the user's own run.
//!
//! Build: `cargo build -p storvald --release --example start_lines`.

use std::sync::Arc;

use storvald::AppState;
use storvald::programs::{OsPrograms, Programs};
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
    let args: Vec<String> = std::env::args().collect();
    let is_as_left: bool = args.iter().any(|arg| arg == "--as-left");
    let start: storvald::Start = storvald::Start { data_folder: is_as_left.then(storvald::settings::data_folder), programs: is_as_left.then(|| Arc::new(OsPrograms::default()) as Arc<dyn Programs>), ..storvald::Start::default() };
    let program: Program<AppState> = storvald::program(start).expect("Storvald's pages");
    // `--draw-with gpu` or `--draw-with cpu-then-gpu`: a start timed each
    // way with one program.
    let options: StartOptions = StartOptions { remembers_window: is_as_left, draw_with: StartOptions::from_args(&args).draw_with, ..StartOptions::window("Storvald", storvald::WINDOW_SIZE_EPX) };
    turbodot::start(options, program).expect("a window");
}
