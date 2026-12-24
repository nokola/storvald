//! Keeps two threads from making the same thing.
//!
//! Needed because a round starts with hundreds of functions that call the same
//! ones: two of five were read from the source twice.

use std::hash::Hash;
use std::sync::{Condvar, Mutex};

use rustc_hash::FxHashSet;

/// What some thread is making right now.
///
/// WARNING: only for work that waits for nothing else in here. Two threads that
/// each wait for what the other one is at would never go on.
pub(crate) struct AtWork<K> {
    all: Mutex<FxHashSet<K>>,
    is_done: Condvar,
}

impl<K> Default for AtWork<K> {
    fn default() -> AtWork<K> {
        AtWork { all: Mutex::default(), is_done: Condvar::new() }
    }
}

impl<K: Clone + Eq + Hash> AtWork<K> {
    /// Whether this thread is to make it: then `end` has to follow. `false`:
    /// another one was at it, and is done now.
    pub fn begin(&self, what: &K) -> bool {
        let mut all = self.all.lock().unwrap();
        if all.insert(what.clone()) {
            return true;
        }
        while all.contains(what) {
            all = self.is_done.wait(all).unwrap();
        }
        false
    }

    pub fn end(&self, what: &K) {
        self.all.lock().unwrap().remove(what);
        self.is_done.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread;
    use std::time::Duration;

    use super::*;

    #[test]
    fn many_threads_make_it_once() {
        let (at_work, made) = (AtWork::<u32>::default(), AtomicU32::new(0));
        let make = || {
            while made.load(Ordering::SeqCst) == 0 {
                if at_work.begin(&7) {
                    if made.load(Ordering::SeqCst) == 0 {
                        thread::sleep(Duration::from_millis(20));
                        made.fetch_add(1, Ordering::SeqCst);
                    }
                    at_work.end(&7);
                }
            }
        };
        thread::scope(|scope| (0..8).for_each(|_| _ = scope.spawn(make)));
        assert_eq!(made.load(Ordering::SeqCst), 1);
    }
}
