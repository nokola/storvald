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
    step: Duration,
    /// False once the ticker is dropped: its thread ends at its next wake.
    is_wanted: Arc<AtomicBool>,
    /// The page drew a frame since the last wake (`seen`).
    is_seen: Arc<AtomicBool>,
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

    /// As `start`, after each whole `step` since `since`: for a drawing that has
    /// another picture then.
    ///
    /// Needed in place of a frame after every other (`Page::needs_frames`): a
    /// screen can show six times as many as the drawing has.
    pub(crate) fn start_each(waker: Waker, since: Instant, step: Duration) -> SecondsTicker {
        let is_wanted: Arc<AtomicBool> = Arc::new(AtomicBool::new(true));
        let is_still_wanted: Arc<AtomicBool> = is_wanted.clone();
        let is_seen: Arc<AtomicBool> = Arc::new(AtomicBool::new(true));
        let was_seen: Arc<AtomicBool> = is_seen.clone();
        let _ = std::thread::Builder::new().name("storvald-seconds".to_string()).spawn(move || {
            while is_still_wanted.load(Ordering::Relaxed) {
                let into_step: Duration = Duration::from_nanos((since.elapsed().as_nanos() % step.as_nanos()) as u64);
                std::thread::sleep(step - into_step + AFTER_THE_SECOND);
                if is_still_wanted.load(Ordering::Relaxed) && was_seen.swap(false, Ordering::Relaxed) {
                    waker.wake();
                }
            }
        });
        SecondsTicker { since, step, is_wanted, is_seen }
    }

    /// The page that counts drew a frame: the window is woken for the next one.
    ///
    /// Needed so a page out of view wakes nobody: TurboDot calls no page that is
    /// not drawn, and this one goes on once it is.
    ///
    /// WARNING: call in each frame of the page. The ticker rests without.
    pub(crate) fn seen(&self) {
        self.is_seen.store(true, Ordering::Relaxed);
    }

    /// The moment its steps count from, and how long each is.
    pub(crate) fn since_and_step(&self) -> (Instant, Duration) {
        (self.since, self.step)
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

    /// Red when a line that counts beside no animation stands still, when a page
    /// out of view wakes the window on and on, or when a ticker that is dropped
    /// does.
    #[test]
    fn it_wakes_the_window_each_step_that_its_page_draws_until_it_is_dropped() {
        let wakes: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
        let counted: Arc<AtomicUsize> = wakes.clone();
        let waker: Waker = Waker::for_test(move || {
            counted.fetch_add(1, Ordering::Relaxed);
        });
        let step: Duration = Duration::from_millis(100);
        let ticker: SecondsTicker = SecondsTicker::start_each(waker, Instant::now(), step);
        std::thread::sleep(step * 3 + step / 2);
        assert_eq!(wakes.load(Ordering::Relaxed), 1, "one, as no frame was drawn after it");
        for _ in 0..3 {
            ticker.seen();
            std::thread::sleep(step);
        }
        let while_wanted: usize = wakes.load(Ordering::Relaxed);
        assert!((2..=4).contains(&while_wanted), "a wake a step: {while_wanted}");
        ticker.seen();
        drop(ticker);
        // One that was on its way as the ticker was dropped may still come, on a
        // busy machine.
        std::thread::sleep(step);
        let after_the_drop: usize = wakes.load(Ordering::Relaxed);
        std::thread::sleep(step * 3);
        assert_eq!(wakes.load(Ordering::Relaxed), after_the_drop, "none after the drop");
    }
}
