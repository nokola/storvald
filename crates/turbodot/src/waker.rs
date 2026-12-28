//! `Waker`: what a thread wakes the window with.

use std::sync::{Arc, OnceLock};

/// Wakes the program's loop from any thread: the window draws a frame, and
/// each page's `frame` is called.
///
/// Needed because a window draws nothing while nothing changes: news that a
/// page's own thread brings (a file that was read, an answer of a server)
/// would show at the next move of the mouse. A page takes one with
/// `host.waker()`, and its thread calls `wake` when it has something:
///
/// ```text
/// let (found, waker) = (self.found.clone(), host.waker());
/// std::thread::spawn(move || {
///     *found.lock().unwrap() = Some(look_for_it());
///     waker.wake();
/// });
/// ```
///
/// State that keeps one for its own threads gets it as it is made:
/// `Program::new_with_waker`.
///
/// A wake before the loop runs (`Loop::run`) does nothing: its first frame
/// comes by itself. Nor does one in a program with no window.
///
/// No `Waker::default()`: a waker comes from its program. Needed because one
/// made apart from its program wakes no window, and nothing says so: news of
/// a thread that took it shows at next move of mouse.
///
/// ```compile_fail,E0599
/// let waker = turbodot::Waker::default();
/// ```
#[derive(Clone)]
pub struct Waker(Arc<OnceLock<Box<Wake>>>);

/// Gets whether a frame is due, or the loop is to look for itself.
type Wake = dyn Fn(bool) + Send + Sync;

impl Waker {
    /// Waker for a test, which has no window: calls `wake`.
    ///
    /// Needed by a test that counts wakes, and with `|| {}` by one that hands
    /// a waker to code it does not test. Never in a program's own code: it
    /// wakes no window there.
    pub fn for_test(wake: impl Fn() + Send + Sync + 'static) -> Waker {
        let waker: Waker = Waker::with_no_loop();
        waker.wake_with(move |_| wake());
        waker
    }

    /// Waker of a program no loop runs yet. Wakes nothing until a loop
    /// takes it (`wake_with`).
    ///
    /// Needed inside TurboDot alone: a program makes its own waker before
    /// its state, and `Loop::run` connects it.
    pub(crate) fn with_no_loop() -> Waker {
        Waker(Arc::default())
    }

    pub fn wake(&self) {
        if let Some(wake) = self.0.get() {
            wake(true);
        }
    }

    /// Wakes the loop to look for news of Rinko's. It draws a frame only for those
    /// that change something.
    #[cfg(feature = "live")]
    pub(crate) fn wake_to_look(&self) {
        if let Some(wake) = self.0.get() {
            wake(false);
        }
    }

    /// From here on every clone of this waker wakes the loop that `wake` does.
    /// `wake` gets whether a frame is due.
    pub(crate) fn wake_with(&self, wake: impl Fn(bool) + Send + Sync + 'static) {
        // An error: it has one already. A loop runs once.
        let _ = self.0.set(Box::new(wake));
    }

    /// Whether there is a loop to wake. None is there in a test's loop, which
    /// never runs.
    #[cfg_attr(not(feature = "window"), allow(dead_code))]
    pub(crate) fn has_a_loop(&self) -> bool {
        self.0.get().is_some()
    }
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Waker({})", if self.0.get().is_some() { "a loop runs" } else { "no loop yet" })
    }
}
