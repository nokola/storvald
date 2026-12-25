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

use std::path::PathBuf;
use std::sync::Arc;

use storvald::keeper_link::{KeeperStart, KeptPrograms};
use storvald::programs::Programs;
use storvald::{AppState, WindowHooks};
use turbodot::{Program, StartOptions};

/// As in `storvald.exe`.
#[cfg(feature = "rinko")]
#[global_allocator]
static MEMORY: rinko::memory::Memory = rinko::memory::Memory;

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
    // Rinko is in this one too, as in `storvald.exe`: a larger program may take
    // longer to start.
    #[cfg(feature = "rinko")]
    if std::env::args().nth(1).is_some_and(|word| word == storvald::live_program::RINKO) {
        let _ = rinko::program::start(&[]);
        return;
    }
    log::set_logger(&StartLines).expect("no logger set before this one");
    log::set_max_level(log::LevelFilter::Info);
    let args: Vec<String> = std::env::args().collect();
    let is_as_left: bool = args.iter().any(|arg| arg == "--as-left");
    let data_folder: Option<PathBuf> = is_as_left.then(storvald::settings::data_folder);
    // As `storvald.exe`'s programs, but a keeper is never started: this
    // program is no keeper, and a timed start starts none.
    let programs: Option<Arc<dyn Programs>> = data_folder.as_deref().map(|data| Arc::new(KeptPrograms::new(data, KeeperStart::None)) as Arc<dyn Programs>);
    let start: storvald::Start = storvald::Start { data_folder: data_folder.clone(), programs, ..storvald::Start::default() };
    let program: Program<AppState> = storvald::program(start).expect("Storvald's pages");
    // `--draw-with gpu` or `--draw-with cpu-then-gpu`: a start timed each
    // way with one program.
    let options: StartOptions = StartOptions { remembers_window: is_as_left, data_folder, draw_with: StartOptions::from_args(&args).draw_with, ..StartOptions::window("Storvald", storvald::WINDOW_SIZE_EPX) };
    turbodot::start_with_hooks(options, program, WindowHooks).expect("a window");
}
