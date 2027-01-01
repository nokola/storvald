//! Memory for live code and what it reads and writes.
//!
//! One range of addresses, taken from the system once: the first part holds
//! code (`regions` shares it out), the rest data, used up from the front.
//!
//! One range, so that an instruction with a 4-byte distance reaches from any
//! live code to any other and to all live data. Close to the program itself
//! where that is free, so that it reaches the compiled code too.

use std::ptr;

#[cfg_attr(windows, path = "memory/windows.rs")]
#[cfg_attr(unix, path = "memory/unix.rs")]
mod system;

/// Only what is used takes memory.
///
/// Far less in this crate's tests: they start dozens of programs in one
/// process, none gives its range back, and each has to find room close to it
/// (`starts_near`).
const RANGE_BYTES: usize = if cfg!(test) { 1 << 24 } else { 1 << 30 };

/// The part for code. Smaller than the one for data, because old code is
/// freed, and old data is not.
pub const CODE_BYTES: usize = RANGE_BYTES / 4;
const DATA_BYTES: usize = RANGE_BYTES - CODE_BYTES;

/// How much data memory is made usable at once.
const DATA_STEP_BYTES: usize = 1 << 16;

pub struct Memory {
    start: usize,
    data_used: usize,
    /// Up to here the data part can be written.
    data_ready: usize,
}

impl Memory {
    /// Takes the range from the system, near the program.
    ///
    /// Gotcha: with no room there it lies anywhere, and a function with a loop
    /// is then refused, for it can't reach the byte that stops it
    /// (`stop::rinko_stop`).
    pub fn reserve() -> Result<Memory, String> {
        if !cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
            return Err("live code can't run on this kind of processor".into());
        }
        // An address inside the program. This function is as good as any.
        let program: usize = Memory::reserve as *const () as usize;
        let reserve = |start: usize| system::reserve(start, CODE_BYTES, DATA_BYTES);
        let start: usize = starts_near(program).find_map(reserve).or_else(|| reserve(0)).ok_or_else(|| format!("the system has no free range of {} MB", RANGE_BYTES >> 20))?;
        Ok(Memory { start, data_used: 0, data_ready: 0 })
    }

    /// Where the range starts, with the part for code.
    pub fn start(&self) -> usize {
        self.start
    }

    /// Fills memory for code that nothing is in yet. After it the code runs
    /// and can no longer be written. Returns how many bytes that took: whole
    /// pages, so that the next code touches none that runs.
    pub fn write_code(&self, start: usize, code: &[u8]) -> Result<usize, String> {
        let size: usize = code.len().next_multiple_of(system::page_bytes());
        system::open_code(start, size)?;
        // SAFETY: `regions` gave these pages to this code alone.
        unsafe { ptr::copy_nonoverlapping(code.as_ptr(), ptr::with_exposed_provenance_mut(start), code.len()) };
        system::close_code(start, size)?;
        Ok(size)
    }

    /// Memory for code that nothing uses any more. `write_code` may fill it
    /// again.
    pub fn give_back(&self, start: usize, size: usize) {
        system::give_back(start, size);
    }

    #[cfg(all(test, target_arch = "x86_64"))]
    pub fn data_bytes(&self) -> usize {
        self.data_used
    }

    /// Zeros. `align` is a power of two. Never freed: a value anywhere in the
    /// program can hold the address of a constant.
    pub fn take_data(&mut self, size: usize, align: usize) -> Result<usize, String> {
        let at: usize = self.data_used.next_multiple_of(align);
        let end: usize = at + size;
        if end > DATA_BYTES {
            return Err("the memory for live data is used up: start the program again".into());
        }
        if end > self.data_ready {
            let ready: usize = end.next_multiple_of(DATA_STEP_BYTES);
            system::open_data(self.start + CODE_BYTES + self.data_ready, ready - self.data_ready)?;
            self.data_ready = ready;
        }
        self.data_used = end;
        Ok(self.start + CODE_BYTES + at)
    }
}

/// Where the range may start so that a distance of 2 GB reaches from each end
/// of it to each end of the program (up to 500 MB large): below it first, then
/// above.
fn starts_near(program: usize) -> impl Iterator<Item = usize> {
    const STEP_BYTES: usize = if RANGE_BYTES < 1 << 26 { RANGE_BYTES } else { 1 << 26 };
    /// How far away from the program the range may start or end.
    const FARTHEST_BYTES: usize = 3 << 29;
    const PROGRAM_BYTES: usize = 1 << 29;
    let program: usize = program & !(STEP_BYTES - 1);
    let below = (RANGE_BYTES..=FARTHEST_BYTES).step_by(STEP_BYTES).filter_map(move |distance| program.checked_sub(distance));
    let above = (PROGRAM_BYTES..=PROGRAM_BYTES + FARTHEST_BYTES - RANGE_BYTES).step_by(STEP_BYTES).map(move |distance| program + distance);
    below.chain(above).filter(|start| *start != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As large as in a program that is no test.
    #[test]
    fn there_is_room_for_a_whole_range_away_from_the_program() {
        assert!(system::reserve(0, 1 << 28, 3 << 28).is_some());
    }
}
