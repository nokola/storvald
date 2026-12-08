//! Opens the notes program (`lib.rs`) in a window on a PC, stays until the
//! window is closed. Run it with `cargo run -p turbodot-example-notes`.
//! Esc is back.

use turbodot::StartOptions;
use turbodot::gogo::SizeEpx;

/// Returns why the pages or the window could not show.
fn main() -> Result<(), String> {
    turbodot::start(StartOptions::window("Notes", SizeEpx::new(960.0, 640.0)), turbodot_example_notes::program()?)
}
