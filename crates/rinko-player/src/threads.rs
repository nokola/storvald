//! Which code the program's threads are in.

#[cfg_attr(all(windows, target_arch = "x86_64"), path = "threads/windows.rs")]
#[cfg_attr(not(all(windows, target_arch = "x86_64")), path = "threads/none.rs")]
mod system;

/// Whether `mark_blocks_in_use` works on this system. Where it does not, no
/// code is ever freed.
pub const CAN_LOOK: bool = cfg!(all(windows, target_arch = "x86_64"));

/// Marks each block that a thread is in, or will return into. The blocks lie
/// side by side from `start` on. Returns whether it saw every thread: if not,
/// a block without a mark can be in use.
///
/// Takes every value on a thread's stack that could be an address for one.
/// That can mark a block too many, never one too few.
///
/// WARNING: a program that switches between stacks of its own (fibers) can
/// have more stacks than threads. Nobody sees those.
pub fn mark_blocks_in_use(start: usize, block_bytes: usize, blocks: &mut [bool]) -> bool {
    system::each_stack(&mut |words| {
        for word in words {
            if let Some(block) = word.checked_sub(start).and_then(|at| blocks.get_mut(at / block_bytes)) {
                *block = true;
            }
        }
    })
}
