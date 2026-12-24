//! Tells the system how to get out of live functions, so that a panic raised
//! below one reaches the `catch_unwind` above it.

#[cfg_attr(all(windows, target_arch = "x86_64"), path = "unwind/windows.rs")]
#[cfg_attr(unix, path = "unwind/unix.rs")]
#[cfg_attr(not(any(unix, all(windows, target_arch = "x86_64"))), path = "unwind/none.rs")]
mod system;

pub use system::{UnwindTable, data_of};

/// Unwind data wants to start at such an address.
pub const DATA_ALIGN: usize = 8;
