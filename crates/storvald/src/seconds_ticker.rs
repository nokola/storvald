//! Wakes the window just after each whole second since a moment, for a line
//! that says how long something has taken.
//!
//! Needed because a window in which nothing moves draws no frame: a line
//! that counts seconds beside no animation would stand at its first number.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use turbodot::Waker;

/// How long after a whole second the window is woken, so that the frame it
/// draws finds the new second on the clock.
const AFTER_THE_SECOND: Duration = Duration::from_millis(20);

/// Wakes the window once a second until it is dropped.
pub(crate) struct SecondsTicker {
    since: Instant,
    /// False once the ticker is dropped: its thread ends at its next wake.
    is_wanted: Arc<AtomicBool>,
}

impl SecondsTicker {
    /// Starts a thread that wakes the window with `waker` just after each
    /// whole second since `since`.
    ///
    /// Gotcha: when the OS has no thread to give, nothing wakes the window,
    /// and the line says a new second with the next frame drawn for
    /// another reason.
    pub(crate) fn start(waker: Waker, since: Instant) -> SecondsTicker {
        SecondsTicker::start_each(waker, since, Duration::from_secs(1))
    }

    /// As `start`, after each whole `step` since `since`. Apart for a test,
    /// which has no second to wait.
    fn start_each(waker: Waker, since: Instant, step: Duration) -> SecondsTicker {
        let is_wanted: Arc<AtomicBool> = Arc::new(AtomicBool::new(true));
        let is_still_wanted: Arc<AtomicBool> = is_wanted.clone();
        let _ = std::thread::Builder::new().name("storvald-seconds".to_string()).spawn(move || {
            while is_still_wanted.load(Ordering::Relaxed) {
                let into_step: Duration = Duration::from_nanos((since.elapsed().as_nanos() % step.as_nanos()) as u64);
                std::thread::sleep(step - into_step + AFTER_THE_SECOND);
                if is_still_wanted.load(Ordering::Relaxed) {
                    waker.wake();
                }
            }
        });
        SecondsTicker { since, is_wanted }
    }

    /// The moment its seconds count from.
    pub(crate) fn since(&self) -> Instant {
        self.since
    }
}

impl Drop for SecondsTicker {
    fn drop(&mut self) {
        self.is_wanted.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Red when a line that counts beside no animation stands still, or
    /// when a ticker that is dropped goes on waking the window.
    #[test]
    fn it_wakes_the_window_each_step_until_it_is_dropped() {
        let wakes: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
        let counted: Arc<AtomicUsize> = wakes.clone();
        let waker: Waker = Waker::for_test(move || {
            counted.fetch_add(1, Ordering::Relaxed);
        });
        let step: Duration = Duration::from_millis(100);
        let ticker: SecondsTicker = SecondsTicker::start_each(waker, Instant::now(), step);
        std::thread::sleep(step * 3 + step / 2);
        let while_wanted: usize = wakes.load(Ordering::Relaxed);
        assert!((1..=3).contains(&while_wanted), "a wake a step: {while_wanted}");
        drop(ticker);
        // One that was on its way as the ticker was dropped may still come, on a
        // busy machine.
        std::thread::sleep(step);
        let after_the_drop: usize = wakes.load(Ordering::Relaxed);
        std::thread::sleep(step * 3);
        assert_eq!(wakes.load(Ordering::Relaxed), after_the_drop, "none after the drop");
    }
}
