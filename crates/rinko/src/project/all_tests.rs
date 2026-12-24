//! A crate that Rinko gives to the tests of a project (`load.rs`). It is live
//! code, and no part of the crate `rinko`.

use std::io::set_output_capture;
use std::sync::{Arc, Mutex};

/// `TestRun::keeps_prints`.
///
/// `std` has both functions for the `main` that rustc writes for tests, and for
/// nobody else: a new Rust can drop them.
pub extern "C-unwind" fn keep_prints(prints: *const Mutex<Vec<u8>>) {
    // SAFETY: the player gives an `Arc` away.
    set_output_capture(Some(unsafe { Arc::from_raw(prints) }));
    std::thread::add_spawn_hook(|_| {
        // It can only be taken, or be another.
        let prints: Option<Arc<Mutex<Vec<u8>>>> = set_output_capture(None);
        set_output_capture(prints.clone());
        || _ = set_output_capture(prints)
    });
}
