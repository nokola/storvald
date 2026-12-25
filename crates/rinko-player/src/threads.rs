//! Which code the program's threads are in.

use std::ops::Range;

#[cfg_attr(all(windows, target_arch = "x86_64"), path = "threads/windows.rs")]
#[cfg_attr(not(all(windows, target_arch = "x86_64")), path = "threads/none.rs")]
mod system;

/// Whether the player can look at other threads' stacks on this system. Where
/// it can't, no code is ever freed, and `other_thread_in` finds nothing.
pub const CAN_LOOK: bool = cfg!(all(windows, target_arch = "x86_64"));

/// Marks each block that a thread is in, or will return into. The blocks lie
/// side by side from `start` on. Returns whether it saw every thread: if not,
/// a block without a mark can be in use.
///
/// Takes every value on a thread's stack that could be an address for one: also
/// one that an ended call left there. That can mark a block too many, never one
/// too few.
///
/// WARNING: a program that switches between stacks of its own (fibers) can
/// have more stacks than threads. Nobody sees those.
pub fn mark_blocks_in_use(start: usize, block_bytes: usize, blocks: &mut [bool]) -> bool {
    let mut mark = |words: &[usize]| {
        for word in words {
            if let Some(block) = word.checked_sub(start).and_then(|at| blocks.get_mut(at / block_bytes)) {
                *block = true;
            }
        }
    };
    system::own_stack(&mut mark) && system::other_stacks(&mut mark)
}

/// Which of these pieces of code another thread than this one is in, or will
/// return into: `is_found` gets it. By the same values as `mark_blocks_in_use`.
/// Returns whether it saw every other thread.
///
/// `code`: sorted, none in another.
pub fn find_in(code: &[Range<usize>], is_found: &mut [bool]) -> bool {
    let (Some(first), Some(last)) = (code.first(), code.last()) else { return true };
    let all: Range<usize> = first.start..last.end;
    system::other_stacks(&mut |words| {
        for word in words.iter().filter(|word| all.contains(word)) {
            if let Some(at) = code.partition_point(|one| one.start <= *word).checked_sub(1).filter(|at| code[*at].contains(word)) {
                is_found[at] = true;
            }
        }
    })
}

/// The first of these pieces of code that another thread can be in. `None` also on
/// a system where nobody can look.
pub fn other_thread_in(code: &[Range<usize>]) -> Option<usize> {
    let mut is_found: Vec<bool> = vec![false; code.len()];
    find_in(code, &mut is_found);
    is_found.iter().position(|is_found| *is_found)
}
