//! Threads whose work can wait.

/// Has the calling thread run only when no other one wants the processor, for as
/// long as it lives. Where the system says no, it runs like all others.
#[cfg(windows)]
pub fn let_others_go_first() {
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    }
    const THREAD_PRIORITY_LOWEST: i32 = -2;
    // SAFETY: the first gives a number that stands for the calling thread, and
    // the second changes only how that one is chosen.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

#[cfg(target_os = "macos")]
pub fn let_others_go_first() {
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(class: u32, within: i32) -> i32;
    }
    const QOS_CLASS_UTILITY: u32 = 0x11;
    // SAFETY: it changes only how the calling thread is chosen.
    unsafe { pthread_set_qos_class_self_np(QOS_CLASS_UTILITY, 0) };
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn let_others_go_first() {
    unsafe extern "C" {
        fn setpriority(which: i32, who: u32, nice: i32) -> i32;
    }
    const PRIO_PROCESS: i32 = 0;
    const NICEST: i32 = 19;
    // SAFETY: it changes only how the calling thread is chosen. Linux means that
    // thread by 0, and not its process.
    unsafe { setpriority(PRIO_PROCESS, 0, NICEST) };
}
