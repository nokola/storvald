//! Memory from Windows.

use std::io::Error;
use std::ptr;

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_DECOMMIT, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_NOACCESS, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

pub fn page_bytes() -> usize {
    4096
}

/// `start` 0: anywhere. `None`: not free there.
pub fn reserve(start: usize, code_bytes: usize, data_bytes: usize) -> Option<usize> {
    // SAFETY: reserving changes no memory that is in use.
    let at = unsafe { VirtualAlloc(ptr::with_exposed_provenance(start), code_bytes + data_bytes, MEM_RESERVE, PAGE_NOACCESS) };
    (!at.is_null()).then_some(at as usize)
}

/// Pages for code, writable until `close_code`.
pub fn open_code(start: usize, size: usize) -> Result<(), String> {
    open_data(start, size)
}

pub fn open_data(start: usize, size: usize) -> Result<(), String> {
    // SAFETY: the pages are in the range `reserve` took, and unused.
    let at = unsafe { VirtualAlloc(ptr::with_exposed_provenance(start), size, MEM_COMMIT, PAGE_READWRITE) };
    if at.is_null() { Err(format!("no memory for live code: {}", Error::last_os_error())) } else { Ok(()) }
}

/// The code is written: from now on it runs and can't be written.
pub fn close_code(start: usize, size: usize) -> Result<(), String> {
    let start = ptr::with_exposed_provenance(start);
    let mut before: u32 = 0;
    // SAFETY: the pages are whole and hold nothing but this code.
    let is_done: bool = unsafe { VirtualProtect(start, size, PAGE_EXECUTE_READ, &mut before) != 0 && FlushInstructionCache(GetCurrentProcess(), start, size) != 0 };
    if is_done { Ok(()) } else { Err(format!("the system does not let live code run: {}", Error::last_os_error())) }
}

/// The pages stay reserved. When Windows refuses, they only stay in memory.
pub fn give_back(start: usize, size: usize) {
    // SAFETY: no thread is in this code, and nothing leads to it.
    unsafe { VirtualFree(ptr::with_exposed_provenance_mut(start), size, MEM_DECOMMIT) };
}
