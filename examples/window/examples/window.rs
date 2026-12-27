//! Opens the window example (`src/lib.rs`) in a window, as `src/main.rs`
//! does.
//!
//! Needed because cargo finds `cargo run --example window` from the
//! repository's folder only by this file, and names it in the list that
//! `cargo run --example` prints.

fn main() {
    gogo_example_window::run_in_window()
}
