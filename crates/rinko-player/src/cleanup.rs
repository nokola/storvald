//! Drops what a live function holds when a panic passes it: a `MutexGuard`,
//! that opens its lock again, or a `RefMut`.
//!
//! The function's code has no part for that. Rinko sends a list with it, which
//! lies behind its unwind data. The system calls a handler of `unwind`'s for
//! each function on the panic's way, and that one goes through the list.

use std::{mem, ptr};

use crate::message::{AtPanic, DropAtPanic};

/// In the place of what is not there.
const NONE: u32 = u32::MAX;
const NO_PLACE: i32 = i32::MIN;

/// The list starts with how many calls it has, then how many drops.
const HEAD_BYTES: usize = 8;

/// The calls follow.
#[repr(C)]
#[derive(Clone, Copy)]
struct Call {
    returns_to: u32,
    first: u32,
}

/// Then the drops. The fields are `DropAtPanic`'s.
#[repr(C)]
#[derive(Clone, Copy)]
struct Drop {
    function: usize,
    at: i32,
    behind: u32,
    extra_at: i32,
    flag_at: i32,
    then: u32,
    unused: u32,
}

/// The list's bytes, with a 0 for the address of each function. Empty: a panic
/// drops nothing here.
pub fn list_of(from: &AtPanic) -> Result<Vec<u8>, String> {
    if from.calls.is_empty() {
        return if from.drops.is_empty() { Ok(Vec::new()) } else { Err("a list of drops that no call needs".into()) };
    }
    let is_there = |(_, first): &(u32, u32)| (*first as usize) < from.drops.len();
    // Each drop leads to an earlier one, so every way through them ends.
    let ends = |(index, drop): (usize, &DropAtPanic)| drop.then.is_none_or(|then| (then as usize) < index);
    if !from.calls.iter().all(is_there) || !from.drops.iter().enumerate().all(ends) {
        return Err("the list of what a panic drops is broken".into());
    }
    let mut list: Vec<u8> = Vec::with_capacity(list_bytes(from));
    list.extend_from_slice(&(from.calls.len() as u32).to_ne_bytes());
    list.extend_from_slice(&(from.drops.len() as u32).to_ne_bytes());
    for (returns_to, first) in &from.calls {
        list.extend_from_slice(&returns_to.to_ne_bytes());
        list.extend_from_slice(&first.to_ne_bytes());
    }
    for drop in &from.drops {
        list.extend_from_slice(&0_usize.to_ne_bytes());
        list.extend_from_slice(&drop.at.to_ne_bytes());
        list.extend_from_slice(&drop.behind.unwrap_or(NONE).to_ne_bytes());
        list.extend_from_slice(&drop.extra_at.unwrap_or(NO_PLACE).to_ne_bytes());
        list.extend_from_slice(&drop.flag_at.unwrap_or(NO_PLACE).to_ne_bytes());
        list.extend_from_slice(&drop.then.unwrap_or(NONE).to_ne_bytes());
        list.extend_from_slice(&[0; 4]);
    }
    Ok(list)
}

/// How long the list is.
pub fn list_bytes(from: &AtPanic) -> usize {
    if from.calls.is_empty() { 0 } else { function_at(from, from.drops.len()) }
}

/// Where in the list the address of a drop's function goes.
pub fn function_at(from: &AtPanic, drop: usize) -> usize {
    HEAD_BYTES + from.calls.len() * size_of::<Call>() + drop * size_of::<Drop>()
}

/// Drops everything that a function holds at the call that returns to
/// `returns_to`, counted from the start of its code.
///
/// # Safety
///
/// `list` is the function's own, with its addresses. `base` is that of a frame
/// of the function (`DropAtPanic`), which is stopped at that call.
#[cfg_attr(not(any(unix, all(windows, target_arch = "x86_64"))), expect(dead_code, reason = "no live code runs on this system"))]
pub unsafe fn run(list: *const u8, returns_to: usize, base: *mut u8) {
    // SAFETY: `list_of` made the list. The places are in the frame, and hold
    // what Rinko says while the function is at this call.
    unsafe {
        let call_count: usize = list.cast::<u32>().read_unaligned() as usize;
        let calls: *const Call = list.add(HEAD_BYTES).cast();
        let drops: *const Drop = calls.add(call_count).cast();
        let call: Option<Call> = (0..call_count).map(|index| calls.add(index).read_unaligned()).find(|call| call.returns_to as usize == returns_to);
        let mut next: u32 = call.map_or(NONE, |call| call.first);
        while next != NONE {
            let drop: Drop = drops.add(next as usize).read_unaligned();
            next = drop.then;
            if drop.flag_at != NO_PLACE && base.offset(drop.flag_at as isize).read() == 0 {
                continue;
            }
            let place: *mut u8 = base.offset(drop.at as isize);
            let value: *mut u8 = if drop.behind == NONE { place } else { place.cast::<*mut u8>().read_unaligned().add(drop.behind as usize) };
            let extra: usize = if drop.extra_at == NO_PLACE { 0 } else { base.offset(drop.extra_at as isize).cast::<usize>().read_unaligned() };
            drop_or_abort(drop.function, value, extra);
        }
    }
}

/// A panic while a panic drops something ends the program, as it does with
/// rustc: nothing gets out of an `extern "C"` function.
unsafe extern "C" fn drop_or_abort(function: usize, value: *mut u8, extra: usize) {
    // SAFETY: Rinko names functions that take the address of a value, and gives
    // them one of theirs. Those without a second word don't look at it.
    unsafe {
        let function: unsafe extern "C-unwind" fn(*mut u8, usize) = mem::transmute(ptr::with_exposed_provenance::<()>(function));
        function(value, extra);
    }
}
