//! Follows the stack on Linux, Android and macOS, by the same tables a panic
//! goes by.

use std::ffi::{c_int, c_void};

unsafe extern "C" {
    fn _Unwind_Backtrace(each: extern "C" fn(*mut c_void, *mut c_void) -> c_int, data: *mut c_void) -> c_int;
    fn _Unwind_GetIP(frame: *mut c_void) -> usize;
}

/// What `take_address` tells `_Unwind_Backtrace`: `_URC_NO_REASON`,
/// `_URC_END_OF_STACK`.
const TO_NEXT_FRAME: c_int = 0;
const END: c_int = 5;

struct Addresses {
    all: Vec<usize>,
    max_count: usize,
}

/// Where each function on the stack goes on when the one below it returns,
/// innermost first.
pub fn return_addresses(max_count: usize) -> Vec<usize> {
    let mut addresses: Addresses = Addresses { all: Vec::new(), max_count };
    // SAFETY: `take_address` gets the list as its data.
    unsafe { _Unwind_Backtrace(take_address, (&raw mut addresses).cast()) };
    addresses.all
}

extern "C" fn take_address(frame: *mut c_void, data: *mut c_void) -> c_int {
    // SAFETY: `data` is the list of `return_addresses`, and `frame` is what
    // the library is at.
    let (addresses, address) = unsafe { (&mut *data.cast::<Addresses>(), _Unwind_GetIP(frame)) };
    if address == 0 || addresses.all.len() == addresses.max_count {
        return END;
    }
    addresses.all.push(address);
    TO_NEXT_FRAME
}
