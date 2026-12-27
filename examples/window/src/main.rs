//! Opens the window example (`lib.rs`) in a window, stays until the window
//! is closed: what `cargo run` starts in this folder.
//!
//! From the repository's folder `cargo run --example window` starts the
//! same (`examples/window.rs`).

fn main() {
    gogo_example_window::run_in_window()
}
