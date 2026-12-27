//! Opens the world example (`lib.rs`) in a window, stays until the window
//! is closed: what `cargo run` starts in this folder.
//!
//! From the repository's folder `cargo run --example world` starts the
//! same (`examples/world.rs`).

/// Returns why the pages or the window could not show.
fn main() -> Result<(), String> {
    turbodot_example_world::run_in_window()
}
