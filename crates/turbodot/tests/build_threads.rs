//! A build thread counts from its start until its guard drops, so a GL
//! frame takes no hold while one runs.
#![cfg(feature = "gpu")]

use turbodot::build_threads::{BuildThread, any_running};

#[test]
fn a_build_thread_counts_until_its_guard_drops() {
    assert!(!any_running(), "no build thread at the start");
    let first: BuildThread = BuildThread::start();
    let second: BuildThread = BuildThread::start();
    assert!(any_running());
    drop(first);
    assert!(any_running(), "one still runs");
    // The guard moves into the thread, so the count ends when the thread does.
    std::thread::spawn(move || drop(second)).join().expect("the thread ends");
    assert!(!any_running(), "both ended");
}
