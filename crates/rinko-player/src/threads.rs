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

/// One of these pieces of code that another thread than this one is in, or will
/// return into. By the same values as `mark_blocks_in_use`.
///
/// `places`: sorted, none in another.
pub fn other_thread_in<T: Copy>(places: &[(Range<usize>, T)]) -> Option<T> {
    let (Some((first, _)), Some((last, _))) = (places.first(), places.last()) else { return None };
    let all: Range<usize> = first.start..last.end;
    let mut found: Option<T> = None;
    system::other_stacks(&mut |words| {
        for word in words.iter().filter(|word| all.contains(word)) {
            let place = places.partition_point(|(code, _)| code.start <= *word).checked_sub(1).map(|index| &places[index]);
            found = found.or(place.filter(|(code, _)| code.contains(word)).map(|(_, what)| *what));
        }
    });
    found
}
