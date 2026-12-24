//! Linux, Android and macOS take each function's `.eh_frame` by itself.

use std::ffi::{c_int, c_void};
use std::ptr;

use super::Around;
use crate::cleanup;
use crate::message::Unwind;

unsafe extern "C" {
    fn __register_frame(entry: *const c_void);
    fn _Unwind_GetIP(context: *mut c_void) -> usize;
    fn _Unwind_GetRegionStart(context: *mut c_void) -> usize;
    fn _Unwind_GetLanguageSpecificData(context: *mut c_void) -> *const c_void;
    fn _Unwind_GetCFA(context: *mut c_void) -> *mut c_void;
}

/// In a handler's `actions` (`_UA_CLEANUP_PHASE`).
const IS_ON_THE_WAY_OUT: c_int = 2;

/// A handler's answer (`_URC_CONTINUE_UNWIND`).
const GO_ON: c_int = 8;

/// GNU's library takes a whole `.eh_frame`, up to a 0. LLVM's, on macOS and
/// Android, takes the function's entry alone.
const TAKES_WHOLE_FRAME: bool = cfg!(all(target_os = "linux", not(target_env = "musl")));

/// Never dropped: code is not freed on these systems (`threads::CAN_LOOK`).
pub struct UnwindTable;

/// The bytes that `add` wants to find beside the code, the `list` of what a
/// panic drops at their end. Empty: the function has none.
pub fn data_of(unwind: &Unwind, list: &[u8], around: &Around) -> Result<Vec<u8>, String> {
    const BROKEN: &str = "the unwind data is broken";
    let (bytes, function_at, cleanup_at) = match unwind {
        Unwind::None => return Ok(Vec::new()),
        Unwind::EhFrame { bytes, function_at, cleanup_at } => (bytes, *function_at, *cleanup_at),
        Unwind::Windows(_) => return Err("the unwind data is another system's".into()),
    };
    let mut data: Vec<u8> = bytes.clone();
    // A 0 ends the frame.
    data.extend_from_slice(&[0; 4]);
    let list_at: usize = around.data + data.len();
    let mut write = |at: u32, address: usize| -> Result<(), String> {
        let place: &mut [u8] = data.get_mut(at as usize..at as usize + size_of::<usize>()).ok_or(BROKEN)?;
        place.copy_from_slice(&address.to_ne_bytes());
        Ok(())
    };
    write(function_at, around.function)?;
    if !list.is_empty() {
        let (handler_at, address_of_list_at) = cleanup_at.ok_or(BROKEN)?;
        write(handler_at, around.handler)?;
        write(address_of_list_at, list_at)?;
    }
    function_entry(&data).ok_or(BROKEN)?;
    data.extend_from_slice(list);
    Ok(data)
}

/// The system calls it for each function with a list that a panic passes,
/// twice: to ask whether it stops there, and on the way out.
pub unsafe extern "C" fn clean_up(_version: c_int, actions: c_int, _class: u64, _exception: *mut c_void, context: *mut c_void) -> c_int {
    if actions & IS_ON_THE_WAY_OUT != 0 {
        // SAFETY: the context is that of a live function, stopped at a call.
        // Its data is the list. What is called the frame's address here is the
        // stack pointer at the call.
        unsafe {
            let returns_to: usize = _Unwind_GetIP(context) - _Unwind_GetRegionStart(context);
            cleanup::run(_Unwind_GetLanguageSpecificData(context).cast(), returns_to, _Unwind_GetCFA(context).cast());
        }
    }
    GO_ON
}

impl UnwindTable {
    pub fn new(_start: usize, _size: usize) -> UnwindTable {
        UnwindTable
    }

    /// `functions`: start, size and the place of the unwind data.
    pub fn add(&mut self, functions: &[(usize, usize, usize)]) -> Result<(), String> {
        for (_, _, frame) in functions {
            let frame: *const u8 = ptr::with_exposed_provenance(*frame);
            // SAFETY: `data_of` made the frame and saw its entry. Its first
            // word is the length of the common part.
            unsafe {
                let entry: usize = 4 + frame.cast::<u32>().read_unaligned() as usize;
                __register_frame(frame.add(if TAKES_WHOLE_FRAME { 0 } else { entry }).cast());
            }
        }
        Ok(())
    }
}

/// Where the function's entry starts: right behind the common part, which has
/// a 0 after its length.
fn function_entry(frame: &[u8]) -> Option<usize> {
    let word = |at: usize| Some(u32::from_ne_bytes(frame.get(at..at + 4)?.try_into().ok()?));
    let entry: usize = 4 + word(0)? as usize;
    (word(4)? == 0 && word(entry)? != 0 && word(entry + 4)? != 0).then_some(entry)
}
