//! Ends live code that does not end by itself.
//!
//! Each loop of live code reads one byte on its way back to the start, and
//! calls `rinko_stopped` when the byte is not 0. That is all it costs a loop
//! that is left alone.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// Why live code shall stop, or 0.
#[allow(non_upper_case_globals, reason = "live code knows it by this name")]
pub static rinko_stop: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Why {
    /// The person asked for it.
    Asked = 1,
    /// A change waits for the next frame, and this one does not end. Stops
    /// only the main thread: the frame is there.
    ChangeWaits = 2,
}

/// A change waits this long for the place between two frames. Then live code
/// that still runs is stopped.
pub const PATIENCE: Duration = Duration::from_secs(2);

/// How long the main thread must be seen in loops before `Why::ChangeWaits`
/// stops it.
///
/// Needed because a frame can take long without a loop, with a file dialog
/// open. The first loop after it would be stopped for nothing.
const LOOPS_FOR: Duration = Duration::from_millis(250);

thread_local! {
    static IS_MAIN: Cell<bool> = const { Cell::new(false) };
    /// When this thread came to `rinko_stopped` first, since the last `clear`.
    static LOOPS_SINCE: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub fn this_is_the_main_thread() {
    IS_MAIN.set(true);
}

pub fn ask(why: Why) {
    match why {
        Why::Asked => rinko_stop.store(why as u8, Ordering::Relaxed),
        // The person's word stands above it.
        Why::ChangeWaits => _ = rinko_stop.compare_exchange(0, why as u8, Ordering::Relaxed, Ordering::Relaxed),
    }
}

/// Stops nothing for this reason any more.
pub fn forget(why: Why) {
    _ = rinko_stop.compare_exchange(why as u8, 0, Ordering::Relaxed, Ordering::Relaxed);
}

/// On the main thread, when no live code runs there.
pub fn clear() {
    rinko_stop.store(0, Ordering::Relaxed);
    LOOPS_SINCE.set(None);
}

/// Panics when this thread shall stop. Else it returns, and the loop goes on.
pub extern "C-unwind" fn rinko_stopped() {
    let why: u8 = rinko_stop.load(Ordering::Relaxed);
    if why == Why::Asked as u8 {
        clear();
        panic!("stopped");
    }
    if why == Why::ChangeWaits as u8 && IS_MAIN.get() {
        let since: Instant = LOOPS_SINCE.get().unwrap_or_else(Instant::now);
        LOOPS_SINCE.set(Some(since));
        if since.elapsed() >= LOOPS_FOR {
            clear();
            panic!("stopped: this ran for more than {} seconds and a change was waiting", PATIENCE.as_secs());
        }
    }
}

/// Whether a panic at this place in the source is `rinko_stopped`'s.
pub fn is_own_file(file: &str) -> bool {
    file == file!()
}
