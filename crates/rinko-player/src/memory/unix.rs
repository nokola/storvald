//! Memory from Linux, Android and macOS.

use std::io::Error;
use std::ptr;

pub fn page_bytes() -> usize {
    // SAFETY: asks for a number.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize }
}

/// At `start` or, when that is 0, anywhere. `None`: not free there.
fn map(start: usize, size: usize, access: i32, flags: i32) -> Option<usize> {
    // SAFETY: without `MAP_FIXED` a map never takes the place of another.
    let at = unsafe { libc::mmap(ptr::with_exposed_provenance_mut(start), size, access, libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE | flags, -1, 0) };
    if at == libc::MAP_FAILED {
        return None;
    }
    // The system takes `start` as a wish.
    if start != 0 && at as usize != start {
        // SAFETY: the piece was mapped a moment ago and nothing is in it.
        unsafe { libc::munmap(at, size) };
        return None;
    }
    Some(at as usize)
}

fn protect(start: usize, size: usize, access: i32) -> Result<(), String> {
    // SAFETY: the pages are whole and in the range `reserve` took.
    let is_done: bool = unsafe { libc::mprotect(ptr::with_exposed_provenance_mut(start), size, access) } == 0;
    if is_done { Ok(()) } else { Err(format!("no memory for live code: {}", Error::last_os_error())) }
}

pub fn open_data(start: usize, size: usize) -> Result<(), String> {
    protect(start, size, libc::PROT_READ | libc::PROT_WRITE)
}

/// Nothing to do: `open_code` makes the same pages writable again.
pub fn give_back(_start: usize, _size: usize) {}

pub use code_pages::{close_code, open_code, reserve};

/// Most systems: a page is made writable, then runnable.
#[cfg(not(all(target_vendor = "apple", target_arch = "aarch64")))]
mod code_pages {
    /// `start` 0: anywhere. `None`: not free there.
    pub fn reserve(start: usize, code_bytes: usize, data_bytes: usize) -> Option<usize> {
        super::map(start, code_bytes + data_bytes, libc::PROT_NONE, 0)
    }

    /// Pages for code, writable until `close_code`.
    pub fn open_code(start: usize, size: usize) -> Result<(), String> {
        super::open_data(start, size)
    }

    /// The code is written: from now on it runs and can't be written.
    pub fn close_code(start: usize, size: usize) -> Result<(), String> {
        #[cfg(target_arch = "aarch64")]
        forget_old_instructions(start, size);
        super::protect(start, size, libc::PROT_READ | libc::PROT_EXEC)
    }

    /// Needed because Arm reads instructions through a cache of their own,
    /// which does not notice that new ones were written.
    #[cfg(target_arch = "aarch64")]
    fn forget_old_instructions(start: usize, size: usize) {
        /// No arm64 processor has shorter cache lines.
        const LINE_BYTES: usize = 16;
        let lines = (start..start + size).step_by(LINE_BYTES);
        // SAFETY: these change no memory, only what the processor remembers.
        unsafe {
            lines.clone().for_each(|line| std::arch::asm!("dc cvau, {0}", in(reg) line));
            std::arch::asm!("dsb ish");
            lines.for_each(|line| std::arch::asm!("ic ivau, {0}", in(reg) line));
            std::arch::asm!("dsb ish", "isb");
        }
    }
}

/// Apple's own processors: a page that was once runnable can't be made
/// writable, but for one kind (`MAP_JIT`). Those pages are both, and each
/// thread chooses for itself which of the two it may do now.
#[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
mod code_pages {
    unsafe extern "C" {
        fn sys_icache_invalidate(start: *mut std::ffi::c_void, size: usize);
    }

    /// `start` 0: anywhere. `None`: not free there.
    pub fn reserve(start: usize, code_bytes: usize, data_bytes: usize) -> Option<usize> {
        if start != 0 {
            return reserve_pieces(start, code_bytes, data_bytes);
        }
        // Asked for the first piece alone, the system gives the first place
        // that is large enough for it, and the second has no room behind it.
        let free: usize = super::map(0, code_bytes + data_bytes, libc::PROT_NONE, 0)?;
        unmap(free, code_bytes + data_bytes);
        reserve_pieces(free, code_bytes, data_bytes).or_else(|| reserve_pieces(0, code_bytes, data_bytes))
    }

    /// Two, because only the part for code is of that kind.
    fn reserve_pieces(start: usize, code_bytes: usize, data_bytes: usize) -> Option<usize> {
        let code: usize = super::map(start, code_bytes, libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC, libc::MAP_JIT)?;
        let has_data: bool = super::map(code + code_bytes, data_bytes, libc::PROT_NONE, 0).is_some();
        if !has_data {
            unmap(code, code_bytes);
        }
        has_data.then_some(code)
    }

    /// A piece that was mapped a moment ago.
    fn unmap(start: usize, size: usize) {
        // SAFETY: nothing is in it.
        unsafe { libc::munmap(std::ptr::with_exposed_provenance_mut(start), size) };
    }

    /// Pages for code, writable until `close_code`.
    ///
    /// WARNING: until then this thread can't run any live code.
    pub fn open_code(_start: usize, _size: usize) -> Result<(), String> {
        // SAFETY: this thread is in compiled code until `close_code`.
        unsafe { libc::pthread_jit_write_protect_np(0) };
        Ok(())
    }

    /// The code is written: from now on this thread runs it and can't write
    /// it.
    pub fn close_code(start: usize, size: usize) -> Result<(), String> {
        // SAFETY: the piece is whole and written.
        unsafe {
            libc::pthread_jit_write_protect_np(1);
            sys_icache_invalidate(std::ptr::with_exposed_provenance_mut(start), size);
        }
        Ok(())
    }
}
