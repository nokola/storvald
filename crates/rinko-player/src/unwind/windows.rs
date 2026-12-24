//! Windows on x64 looks a function up in a table: from where to where it goes,
//! and where its unwind data is.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::System::Diagnostics::Debug::{DISPATCHER_CONTEXT, EXCEPTION_RECORD, IMAGE_RUNTIME_FUNCTION_ENTRY, IMAGE_RUNTIME_FUNCTION_ENTRY_0, RtlAddGrowableFunctionTable, RtlDeleteGrowableFunctionTable, RtlGrowFunctionTable};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};

use super::Around;
use crate::cleanup;
use crate::message::Unwind;

/// In the first byte of an `UNWIND_INFO` (`UNW_FLAG_UHANDLER`).
const HAS_UNWIND_HANDLER: u8 = 2 << 3;

/// In an exception's flags (`EXCEPTION_UNWINDING`, `EXCEPTION_EXIT_UNWIND`).
const IS_ON_THE_WAY_OUT: u32 = 2 | 4;

/// A handler's answer (`ExceptionContinueSearch`).
const GO_ON: i32 = 1;

/// No function takes less room than this.
const MIN_FUNCTION_BYTES: usize = 16;

/// The table for one region of code. Windows searches it by halves, so it
/// stays quick after many changes.
pub struct UnwindTable {
    /// The code it is for.
    start: usize,
    size: usize,
    /// Sorted by address: `add` only ever appends. Null until the first one.
    /// Room for as many as can lie in the region; what is not used takes no
    /// memory.
    entries: *mut IMAGE_RUNTIME_FUNCTION_ENTRY,
    count: usize,
    /// Windows' own name for the table. Null until the first entry.
    table: *mut c_void,
}

// SAFETY: the entries belong to the table alone.
unsafe impl Send for UnwindTable {}

/// The bytes that `add` wants to find beside the code, the `list` of what a
/// panic drops at their end. Empty: the function has none, because it leaves
/// the stack as it is.
pub fn data_of(unwind: &Unwind, list: &[u8], around: &Around) -> Result<Vec<u8>, String> {
    let info: &Vec<u8> = match unwind {
        Unwind::None => return Ok(Vec::new()),
        Unwind::Windows(info) => info,
        Unwind::EhFrame { .. } => return Err("the unwind data is another system's".into()),
    };
    let mut data: Vec<u8> = info.clone();
    if !list.is_empty() {
        *data.first_mut().ok_or("the unwind data is broken")? |= HAS_UNWIND_HANDLER;
        data.extend_from_slice(&((around.handler - around.region) as u32).to_ne_bytes());
        data.extend_from_slice(list);
    }
    Ok(data)
}

/// Windows calls it for each function with a list that a panic passes, twice:
/// to ask whether it stops there, and on the way out.
pub unsafe extern "C" fn clean_up(why: *const EXCEPTION_RECORD, frame: *mut u8, _registers: *const c_void, at: *const DISPATCHER_CONTEXT) -> i32 {
    // SAFETY: Windows fills both in. The list is what follows the handler's
    // address in the function's unwind data.
    unsafe {
        if (*why).ExceptionFlags & IS_ON_THE_WAY_OUT != 0 {
            let function: usize = (*at).ImageBase as usize + (*(*at).FunctionEntry).BeginAddress as usize;
            cleanup::run((*at).HandlerData.cast(), (*at).ControlPc as usize - function, frame);
        }
    }
    GO_ON
}

impl UnwindTable {
    pub fn new(start: usize, size: usize) -> UnwindTable {
        UnwindTable { start, size, entries: ptr::null_mut(), count: 0, table: ptr::null_mut() }
    }

    fn max_count(&self) -> usize {
        self.size / MIN_FUNCTION_BYTES
    }

    /// `functions`: start, size and the place of the unwind data, sorted by
    /// start, all of them behind those of the calls before.
    pub fn add(&mut self, functions: &[(usize, usize, usize)]) -> Result<(), String> {
        if functions.is_empty() {
            return Ok(());
        }
        if self.entries.is_null() {
            let size: usize = self.max_count() * size_of::<IMAGE_RUNTIME_FUNCTION_ENTRY>();
            // SAFETY: takes memory nobody uses.
            self.entries = unsafe { VirtualAlloc(ptr::null(), size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) }.cast();
        }
        if self.entries.is_null() || self.count + functions.len() > self.max_count() {
            return Err("no memory for the table of live functions".into());
        }
        let from_start = |address: usize| (address - self.start) as u32;
        for (start, size, data) in functions {
            let data = IMAGE_RUNTIME_FUNCTION_ENTRY_0 { UnwindInfoAddress: from_start(*data) };
            let entry = IMAGE_RUNTIME_FUNCTION_ENTRY { BeginAddress: from_start(*start), EndAddress: from_start(start + size), Anonymous: data };
            // SAFETY: there is room for it, and Windows does not look at it
            // before it is told to.
            unsafe { self.entries.add(self.count).write(entry) };
            self.count += 1;
        }
        self.tell_windows()
    }

    fn tell_windows(&mut self) -> Result<(), String> {
        if !self.table.is_null() {
            // SAFETY: the new entries are written, behind the old ones.
            unsafe { RtlGrowFunctionTable(self.table, self.count as u32) };
            return Ok(());
        }
        // SAFETY: the entries stay where they are until `drop`.
        let status: u32 = unsafe { RtlAddGrowableFunctionTable(&mut self.table, self.entries, self.count as u32, self.max_count() as u32, self.start, self.start + self.size) };
        if status == 0 { Ok(()) } else { Err(format!("Windows does not take the table of live functions (0x{status:x})")) }
    }
}

/// The region is freed: no thread is in its code.
impl Drop for UnwindTable {
    fn drop(&mut self) {
        // SAFETY: nothing looks for these functions any more.
        unsafe {
            if !self.table.is_null() {
                RtlDeleteGrowableFunctionTable(self.table);
            }
            if !self.entries.is_null() {
                VirtualFree(self.entries.cast(), 0, MEM_RELEASE);
            }
        }
    }
}
