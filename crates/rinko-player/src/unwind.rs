//! Tells the system how to get out of live functions, so that a panic raised
//! below one reaches the `catch_unwind` above it.

#[cfg_attr(all(windows, target_arch = "x86_64"), path = "unwind/windows.rs")]
#[cfg_attr(unix, path = "unwind/unix.rs")]
#[cfg_attr(not(any(unix, all(windows, target_arch = "x86_64"))), path = "unwind/none.rs")]
mod system;

pub use system::{UnwindTable, clean_up, data_of};

/// Unwind data wants to start at such an address.
pub const DATA_ALIGN: usize = 8;

/// What unwind data takes up at most besides itself and the list behind it.
pub const EXTRA_BYTES: usize = DATA_ALIGN + 4;

/// Addresses that a function's unwind data names, or counts from.
#[allow(dead_code, reason = "each system needs some of them")]
pub struct Around {
    /// Where the region of the function's code starts.
    pub region: usize,
    pub function: usize,
    /// Where the unwind data will be.
    pub data: usize,
    /// A jump to `clean_up`.
    pub handler: usize,
}
