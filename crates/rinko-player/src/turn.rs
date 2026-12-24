//! Whose turn it is on a computer whose cores all have something to do.
//!
//! Needed because most tests take less than a millisecond, and a new thread
//! waits 30 ms for its turn there: as long as other programs' threads may run
//! before the system takes the next one. So 2,000 threads one after the other,
//! on 15 cores, took 18 to 32 s, and 8 to 12 s with this.

use std::io;
use std::sync::{Arc, Mutex};
use std::thread::{Builder, JoinHandle};

/// Before or among the threads of other programs.
#[derive(Clone, Copy)]
pub enum Turn {
    Next,
    Usual,
}

/// Only on Windows: elsewhere no program may put itself before others.
#[cfg(windows)]
mod system {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_NORMAL};

    use super::{JoinHandle, Turn};

    pub fn set(thread: Option<&JoinHandle<impl Sized>>, turn: Turn) {
        // SAFETY: the handle is this thread's, or `JoinHandle` keeps it open.
        unsafe {
            let thread: HANDLE = thread.map_or_else(|| GetCurrentThread(), |thread| thread.as_raw_handle() as HANDLE);
            let priority = match turn {
                Turn::Next => THREAD_PRIORITY_HIGHEST,
                Turn::Usual => THREAD_PRIORITY_NORMAL,
            };
            // It can fail: then the thread waits for its turn as others do.
            _ = SetThreadPriority(thread, priority);
        }
    }
}

#[cfg(not(windows))]
mod system {
    use super::{JoinHandle, Turn};

    pub fn set(_thread: Option<&JoinHandle<impl Sized>>, _turn: Turn) {}
}

/// This thread's from now on.
pub fn take(turn: Turn) {
    system::set(None::<&JoinHandle<()>>, turn);
}

/// Starts a thread that comes before those of other programs until it runs
/// `what`, and again after that.
pub fn start_next<T: Send + 'static>(thread: Builder, what: impl FnOnce() -> T + Send + 'static) -> io::Result<JoinHandle<T>> {
    let has_turn: Arc<Mutex<()>> = Arc::default();
    let not_yet = has_turn.lock();
    let gets_turn: Arc<Mutex<()>> = has_turn.clone();
    let started: JoinHandle<T> = thread.spawn(move || {
        // Else it could get its turn only while `what` runs, and keep it.
        drop(gets_turn.lock());
        take(Turn::Usual);
        let done: T = what();
        take(Turn::Next);
        done
    })?;
    system::set(Some(&started), Turn::Next);
    drop(not_yet);
    Ok(started)
}

#[cfg(all(test, windows))]
mod tests {
    use std::time::Duration;

    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadPriority, THREAD_PRIORITY_NORMAL};

    use super::*;

    #[test]
    fn what_a_thread_runs_has_the_usual_turn() {
        let priority = || {
            std::thread::sleep(Duration::from_millis(1));
            // SAFETY: the handle is this thread's.
            unsafe { GetThreadPriority(GetCurrentThread()) }
        };
        for _ in 0..20 {
            assert_eq!(start_next(Builder::new(), priority).unwrap().join().unwrap(), THREAD_PRIORITY_NORMAL);
        }
    }
}
