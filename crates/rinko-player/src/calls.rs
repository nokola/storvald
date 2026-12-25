//! Which live functions run on this thread, and at which lines.

use std::ops::Range;
use std::sync::{Arc, PoisonError, RwLock};

use crate::message::{Function, Within};
use crate::name::Name;

#[cfg_attr(all(windows, target_arch = "x86_64"), path = "calls/windows.rs")]
#[cfg_attr(unix, path = "calls/unix.rs")]
#[cfg_attr(not(any(unix, all(windows, target_arch = "x86_64"))), path = "calls/none.rs")]
mod system;

/// A trace names this many live functions, the innermost ones.
const MAX_CALLS: usize = 64;

/// The stack is followed this far.
const MAX_FRAMES: usize = 10_000;

/// One version of a function, where it lies.
#[derive(Clone)]
pub struct Placed {
    pub start: usize,
    pub code_bytes: usize,
    /// Without its code.
    pub function: Arc<Function>,
}

impl Placed {
    pub fn code(&self) -> Range<usize> {
        self.start..self.start + self.code_bytes
    }

    /// The same without its first byte. A thread returns into it behind that one,
    /// and only who puts it in its place or calls it has the address of the first:
    /// on a stack that says nothing of a thread that runs it.
    pub fn code_begun(&self) -> Range<usize> {
        self.start + 1..self.start + self.code_bytes
    }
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

/// Each version of the functions with these names, sorted by address.
pub fn placed_as(is_one: impl Fn(Name) -> bool) -> Vec<Placed> {
    PLACED.read().unwrap_or_else(PoisonError::into_inner).iter().filter(|one| is_one(one.function.name)).cloned().collect()
}

/// Whether this version is still where it was.
pub fn is_there(version: &Placed) -> bool {
    PLACED.read().unwrap_or_else(PoisonError::into_inner).iter().any(|one| one.start == version.start && Arc::ptr_eq(&one.function, &version.function))
}

/// The live functions that called their way to here, innermost first: name,
/// file, line.
pub fn live_calls() -> Vec<(String, String, u32)> {
    let returns: Vec<usize> = system::return_addresses(MAX_FRAMES);
    let placed = PLACED.read().unwrap_or_else(PoisonError::into_inner);
    // One back from where the call returns to: inside the call, whose line it
    // is. Behind it may be the next line.
    returns.into_iter().flat_map(|address| calls_at(&placed, address - 1)).take(MAX_CALLS).collect()
}

/// The live function that has code at this address, after those that were
/// copied into it and are running there.
fn calls_at(placed: &[Placed], address: usize) -> Vec<(String, String, u32)> {
    let Some(Placed { start, code_bytes, function }) = placed.partition_point(|one| one.start <= address).checked_sub(1).map(|index| &placed[index]) else { return Vec::new() };
    let at: usize = address - start;
    if at >= *code_bytes {
        return Vec::new();
    }
    let known = function.lines.partition_point(|line| line.from as usize <= at).checked_sub(1).map(|index| function.lines[index]);
    let (mut line, mut within): (u32, Within) = known.map_or((0, 0), |known| (known.line, known.within));
    let mut calls: Vec<(String, String, u32)> = Vec::new();
    // Each was copied into one before it.
    while let Some(copied) = (within as usize).checked_sub(1).and_then(|index| function.copied.get(index)) {
        calls.push((copied.name.to_string(), copied.file.to_string(), line));
        let outer: Within = copied.called_at.1;
        line = copied.called_at.0;
        within = if outer < within { outer } else { 0 };
    }
    calls.push((function.name.to_string(), function.file.to_string(), line));
    calls
}
