//! The fixed address of each live function: a jump to its newest code.
//!
//! Calls, function pointers and `dyn` tables all use the fixed address, so a
//! new version takes effect everywhere with one write, and a pointer kept
//! from before the change stays good.
//!
//! The jump itself never changes. It reads where to go from a word in data
//! memory, which is written in one piece while other threads jump.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::memory::Memory;
use crate::regions::{Kind, Regions};

const SLOTS_IN_BLOCK: usize = 4096;

/// A jump, filled up to this.
const JUMP_BYTES: usize = 16;

#[derive(Default)]
pub struct Slots {
    /// Where the current block's jumps and words start, and how many are
    /// taken.
    jumps: usize,
    words: usize,
    taken: usize,
    by_name: HashMap<String, SlotsOfFunction>,
}

struct SlotsOfFunction {
    /// Its jump is the function's address, for good.
    fixed: Slot,
    /// See `Places::early` in `loader`.
    early: Option<Slot>,
}

#[derive(Clone, Copy)]
pub struct Slot {
    pub address: usize,
    word: &'static AtomicUsize,
}

impl Slot {
    pub fn point_at(&self, code: usize) {
        self.word.store(code, Ordering::Release);
    }
}

impl Slots {
    /// The function's fixed address, once it has code.
    pub fn address_of(&self, function: &str) -> Option<usize> {
        self.by_name.get(function).map(|slots| slots.fixed.address)
    }

    /// The slot for the function's early copies, once it had one.
    pub fn early(&self, function: &str) -> Option<Slot> {
        self.by_name.get(function)?.early
    }

    /// A slot of no function yet.
    pub fn take(&mut self, memory: &mut Memory, regions: &mut Regions) -> Result<Slot, String> {
        if self.taken == SLOTS_IN_BLOCK || self.jumps == 0 {
            self.start_block(memory, regions)?;
        }
        let at: usize = self.taken;
        self.taken += 1;
        // SAFETY: the block has this word, and it is never freed.
        let word: &'static AtomicUsize = unsafe { AtomicUsize::from_ptr(std::ptr::with_exposed_provenance_mut(self.words + at * size_of::<usize>())) };
        Ok(Slot { address: self.jumps + at * JUMP_BYTES, word })
    }

    /// From now on every call of the function runs this code. `fixed`: its
    /// slot, when it is new.
    pub fn point_at(&mut self, function: &str, code: usize, fixed: Option<Slot>) {
        if let Some(fixed) = fixed {
            self.by_name.entry(function.to_owned()).or_insert(SlotsOfFunction { fixed, early: None });
        }
        if let Some(slots) = self.by_name.get(function) {
            slots.fixed.point_at(code);
            slots.early.inspect(|early| early.point_at(code));
        }
    }

    /// The early copy is done: its slot leads to the function's own code from
    /// now on, and serves the next early copy.
    pub fn keep_early(&mut self, function: &str, early: Slot) {
        if let Some(slots) = self.by_name.get_mut(function) {
            early.point_at(slots.fixed.word.load(Ordering::Relaxed));
            slots.early = Some(early);
        }
    }

    fn start_block(&mut self, memory: &mut Memory, regions: &mut Regions) -> Result<(), String> {
        let jumps: usize = regions.next(Kind::Slots, SLOTS_IN_BLOCK * JUMP_BYTES)?.at;
        let words: usize = memory.take_data(SLOTS_IN_BLOCK * size_of::<usize>(), size_of::<usize>())?;
        let code: Vec<u8> = (0..SLOTS_IN_BLOCK).flat_map(|at| jump(jumps + at * JUMP_BYTES, words + at * size_of::<usize>())).collect();
        regions.put(Kind::Slots, &code, &[], memory)?;
        (self.jumps, self.words, self.taken) = (jumps, words, 0);
        Ok(())
    }
}

fn jump(from: usize, word: usize) -> [u8; JUMP_BYTES] {
    if cfg!(target_arch = "aarch64") { arm_jump(from, word) } else { x64_jump(from, word) }
}

/// `jmp [rip + distance]`: goes where the word says.
fn x64_jump(from: usize, word: usize) -> [u8; JUMP_BYTES] {
    /// The distance counts from the instruction's end.
    const JMP_BYTES: usize = 6;
    // Both are in the one range of 1 GB.
    let distance: i32 = (word as isize - (from + JMP_BYTES) as isize) as i32;
    let mut code: [u8; JUMP_BYTES] = [0xcc; JUMP_BYTES];
    code[..2].copy_from_slice(&[0xff, 0x25]);
    code[2..JMP_BYTES].copy_from_slice(&distance.to_le_bytes());
    code
}

/// `adrp x16, page; ldr x16, [x16, low]; br x16`: goes where the word says.
/// `x16` is the register a jump between two functions may use.
fn arm_jump(from: usize, word: usize) -> [u8; JUMP_BYTES] {
    let pages: usize = (word >> 12).wrapping_sub(from >> 12);
    let adrp: u32 = 0x9000_0010 | ((pages & 3) as u32) << 29 | ((pages >> 2 & 0x7ffff) as u32) << 5;
    let ldr: u32 = 0xf940_0210 | ((word & 0xfff) as u32 >> 3) << 10;
    let mut code: [u8; JUMP_BYTES] = [0; JUMP_BYTES];
    for (at, instruction) in [adrp, ldr, 0xd61f_0200].into_iter().enumerate() {
        code[at * 4..][..4].copy_from_slice(&instruction.to_le_bytes());
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arm_jump_reads_the_word_of_its_slot() {
        // As an assembler makes them of `adrp x16, #0x20003000`, `ldr x16, [x16, #0x468]` and `br x16`.
        let expected: [u32; 3] = [0xf010_0010, 0xf942_3610, 0xd61f_0200];
        let code: [u8; JUMP_BYTES] = arm_jump(0x1_0000_0230, 0x1_2000_3468);
        assert_eq!(code[..12], expected.map(u32::to_le_bytes).concat());
    }
}
