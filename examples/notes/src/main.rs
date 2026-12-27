//! Opens the notes example (`lib.rs`) in a window, stays until the window
//! is closed: what `cargo run` starts in this folder.
//!
//! From the repository's folder `cargo run --example notes` starts the
//! same (`examples/notes.rs`).

/// Returns why the pages or the window could not show.
fn main() -> Result<(), String> {
    turbodot_example_notes::run_in_window()
}
