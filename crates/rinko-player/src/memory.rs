//! Memory for live code and what it reads and writes.
//!
//! One range of addresses, taken from the system once and used up from the
//! front: the first half holds code, the second half data. Nothing in it is
//! ever freed, because code that still runs may use it.
//!
//! One range, so that an instruction with a 4-byte distance reaches from any
//! live code to any other and to all live data. Close to the program itself
//! where that is free, so that it reaches the compiled code too.

use std::ptr;

#[cfg_attr(windows, path = "memory/windows.rs")]
#[cfg_attr(unix, path = "memory/unix.rs")]
mod system;

/// Half of it for code, half for data. Only what is used takes memory.
///
/// Less in this crate's tests: they start many programs in one process, and
/// each has to find room close to it.
const RANGE_BYTES: usize = if cfg!(test) { 1 << 26 } else { 1 << 30 };
const HALF_BYTES: usize = RANGE_BYTES / 2;

/// How much data memory is made usable at once.
const DATA_STEP_BYTES: usize = 1 << 16;

pub struct Memory {
    base: usize,
    code_used: usize,
    data_used: usize,
    /// Up to here the data half can be written.
    data_ready: usize,
}

impl Memory {
    pub fn reserve() -> Result<Memory, String> {
        if !cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
            return Err("live code can't run on this kind of processor".into());
        }
        // An address inside the program. This function is as good as any.
        let program: usize = Memory::reserve as *const () as usize;
        let base: usize = starts_near(program).find_map(|start| system::reserve(start, RANGE_BYTES)).or_else(|| system::reserve(0, RANGE_BYTES)).ok_or("the system has no free range of 1 GB")?;
        Ok(Memory { base, code_used: 0, data_used: 0, data_ready: 0 })
    }

    /// Where the range starts. Windows counts unwind data from here.
    #[cfg(windows)]
    pub fn base(&self) -> usize {
        self.base
    }

    #[cfg(windows)]
    pub fn end(&self) -> usize {
        self.base + RANGE_BYTES
    }

    /// What `take_code` will return next.
    pub fn next_code(&self) -> usize {
        self.base + self.code_used
    }

    /// Room for code, for `write_code` to fill. Whole pages, so that writing it
    /// touches no code that runs.
    pub fn take_code(&mut self, size: usize) -> Result<usize, String> {
        let size: usize = size.next_multiple_of(system::page_bytes());
        if self.code_used + size > HALF_BYTES {
            return Err("the memory for live code is used up".into());
        }
        let start: usize = self.next_code();
        self.code_used += size;
        Ok(start)
    }

    /// Fills what `take_code` gave, once. After it the code runs and can no
    /// longer be written.
    pub fn write_code(&self, start: usize, code: &[u8]) -> Result<(), String> {
        let size: usize = code.len().next_multiple_of(system::page_bytes());
        system::open_code(start, size)?;
        // SAFETY: `take_code` gave these pages to this code alone.
        unsafe { ptr::copy_nonoverlapping(code.as_ptr(), ptr::with_exposed_provenance_mut(start), code.len()) };
        system::close_code(start, size)
    }

    /// Zeros. `align` is a power of two.
    pub fn take_data(&mut self, size: usize, align: usize) -> Result<usize, String> {
        let at: usize = self.data_used.next_multiple_of(align);
        let end: usize = at + size;
        if end > HALF_BYTES {
            return Err("the memory for live data is used up".into());
        }
        if end > self.data_ready {
            let ready: usize = end.next_multiple_of(DATA_STEP_BYTES);
            system::open_data(self.base + HALF_BYTES + self.data_ready, ready - self.data_ready)?;
            self.data_ready = ready;
        }
        self.data_used = end;
        Ok(self.base + HALF_BYTES + at)
    }
}

/// Where the range may start so that a distance of 2 GB reaches from each end
/// of it to each end of the program (up to 500 MB large): below it first, then
/// above.
fn starts_near(program: usize) -> impl Iterator<Item = usize> {
    const STEP_BYTES: usize = 1 << 26;
    /// How far away from the program the range may start or end.
    const FARTHEST_BYTES: usize = 3 << 29;
    const PROGRAM_BYTES: usize = 1 << 29;
    let program: usize = program & !(STEP_BYTES - 1);
    let below = (RANGE_BYTES..=FARTHEST_BYTES).step_by(STEP_BYTES).filter_map(move |distance| program.checked_sub(distance));
    let above = (PROGRAM_BYTES..=PROGRAM_BYTES + FARTHEST_BYTES - RANGE_BYTES).step_by(STEP_BYTES).map(move |distance| program + distance);
    below.chain(above).filter(|start| *start != 0)
}
