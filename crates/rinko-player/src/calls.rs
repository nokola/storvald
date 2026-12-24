//! Which live functions run on this thread, and at which lines.

use std::ops::Range;
use std::sync::{Arc, PoisonError, RwLock};

use crate::message::Function;

#[cfg_attr(all(windows, target_arch = "x86_64"), path = "calls/windows.rs")]
#[cfg_attr(unix, path = "calls/unix.rs")]
#[cfg_attr(not(any(unix, all(windows, target_arch = "x86_64"))), path = "calls/none.rs")]
mod system;

/// A trace names this many live functions, the innermost ones.
const MAX_CALLS: usize = 64;

/// The stack is followed this far.
const MAX_FRAMES: usize = 10_000;

/// One version of a function, where it lies.
pub struct Placed {
    pub start: usize,
    pub function: Arc<Function>,
}

/// Every version of every live function that is still in memory, sorted by
/// address: a thread may run an old one.
static PLACED: RwLock<Vec<Placed>> = RwLock::new(Vec::new());

pub fn add(new: impl Iterator<Item = Placed>) {
    let mut placed = PLACED.write().unwrap_or_else(PoisonError::into_inner);
    placed.extend(new);
    // New code lies behind the old: there is little to sort.
    placed.sort_by_key(|one| one.start);
}

/// The code in this range is gone.
pub fn forget(range: Range<usize>) {
    PLACED.write().unwrap_or_else(PoisonError::into_inner).retain(|one| !range.contains(&one.start));
}

/// The live functions that called their way to here, innermost first: name,
/// file, line.
pub fn live_calls() -> Vec<(String, String, u32)> {
    let returns: Vec<usize> = system::return_addresses(MAX_FRAMES);
    let placed = PLACED.read().unwrap_or_else(PoisonError::into_inner);
    // One back from where the call returns to: inside the call, whose line it
    // is. Behind it may be the next line.
    returns.into_iter().filter_map(|address| call_at(&placed, address - 1)).take(MAX_CALLS).collect()
}

fn call_at(placed: &[Placed], address: usize) -> Option<(String, String, u32)> {
    let index: usize = placed.partition_point(|one| one.start <= address).checked_sub(1)?;
    let Placed { start, function } = &placed[index];
    let at: usize = address - start;
    if at >= function.code.len() {
        return None;
    }
    let line: u32 = match function.lines.partition_point(|(from, _)| *from as usize <= at) {
        0 => 0,
        count => function.lines[count - 1].1,
    };
    Some((function.name.clone(), function.file.clone(), line))
}
