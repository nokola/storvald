//! How much memory this process has to itself. A part of the test and of the
//! program it runs.

#[cfg(windows)]
pub fn own_bytes() -> u64 {
    /// `PROCESS_MEMORY_COUNTERS_EX`.
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        page_faults: u32,
        others: [usize; 8],
        own: usize,
    }
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
    }
    let size: u32 = size_of::<Counters>() as u32;
    let mut counters = Counters { size, ..Counters::default() };
    // SAFETY: the struct is as large as it says.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    counters.own as u64
}

#[cfg(target_os = "linux")]
pub fn own_bytes() -> u64 {
    let status: String = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kib = |name: &str| status.lines().find_map(|line| line.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
    (kib("RssAnon:") + kib("VmSwap:")) * 1024
}

/// Not known here.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn own_bytes() -> u64 {
    0
}
