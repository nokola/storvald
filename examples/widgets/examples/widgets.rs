//! Opens the widgets example (`src/lib.rs`) in a window, as `src/main.rs`
//! does.
//!
//! Needed because cargo finds `cargo run --example widgets` from the
//! repository's folder only by this file, and names it in the list that
//! `cargo run --example` prints.

/// Returns why the pages or the window could not show.
fn main() -> Result<(), String> {
    turbodot_example_widgets::run_in_window()
}
