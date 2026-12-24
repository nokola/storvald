//! Windows on x64 looks a function up in a table: from where to where it goes,
//! and where its unwind data is.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::System::Diagnostics::Debug::{IMAGE_RUNTIME_FUNCTION_ENTRY, IMAGE_RUNTIME_FUNCTION_ENTRY_0, RtlAddGrowableFunctionTable, RtlGrowFunctionTable};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc};

use crate::memory::Memory;
use crate::message::Unwind;

/// Room for this many versions of functions. What is not used takes no
/// memory.
const MAX_FUNCTIONS: usize = 1 << 21;

/// One table for the whole range of live code. Windows searches it by halves,
/// so it stays quick after thousands of changes.
pub struct UnwindTable {
    /// Sorted by address: `add` only ever appends.
    entries: *mut IMAGE_RUNTIME_FUNCTION_ENTRY,
    count: usize,
    /// Windows' own name for the table. Null until the first entry.
    table: *mut c_void,
}

// SAFETY: the entries belong to the table alone.
unsafe impl Send for UnwindTable {}

impl UnwindTable {
    pub fn new() -> Result<UnwindTable, String> {
        const SIZE: usize = MAX_FUNCTIONS * size_of::<IMAGE_RUNTIME_FUNCTION_ENTRY>();
        // SAFETY: takes memory nobody uses.
        let entries = unsafe { VirtualAlloc(ptr::null(), SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) };
        if entries.is_null() {
            return Err("no memory for live code".into());
        }
        Ok(UnwindTable { entries: entries.cast(), count: 0, table: ptr::null_mut() })
    }

    /// `functions`: start, size and unwind data, sorted by start, all of them
    /// behind those of the calls before.
    pub fn add<'a>(&mut self, functions: impl Iterator<Item = (usize, usize, &'a Unwind)>, memory: &mut Memory) -> Result<(), String> {
        let base: usize = memory.base();
        for (start, size, unwind) in functions {
            let info: &[u8] = match unwind {
                Unwind::None => continue,
                Unwind::Windows(info) => info,
                Unwind::EhFrame { .. } => return Err("the unwind data is another system's".into()),
            };
            if self.count == MAX_FUNCTIONS {
                return Err("the table of live functions is full".into());
            }
            let info_at: usize = memory.take_data(info.len(), align_of::<u32>())?;
            // SAFETY: the memory and the entry are new and ours.
            unsafe {
                ptr::copy_nonoverlapping(info.as_ptr(), ptr::with_exposed_provenance_mut(info_at), info.len());
                let info_at = IMAGE_RUNTIME_FUNCTION_ENTRY_0 { UnwindInfoAddress: (info_at - base) as u32 };
                self.entries.add(self.count).write(IMAGE_RUNTIME_FUNCTION_ENTRY { BeginAddress: (start - base) as u32, EndAddress: (start + size - base) as u32, Anonymous: info_at });
            }
            self.count += 1;
        }
        self.tell_windows(memory)
    }

    fn tell_windows(&mut self, memory: &Memory) -> Result<(), String> {
        if self.count == 0 {
            return Ok(());
        }
        if !self.table.is_null() {
            // SAFETY: the new entries are written, behind the old ones.
            unsafe { RtlGrowFunctionTable(self.table, self.count as u32) };
            return Ok(());
        }
        // SAFETY: the entries stay where they are as long as the program runs.
        let status: u32 = unsafe { RtlAddGrowableFunctionTable(&mut self.table, self.entries, self.count as u32, MAX_FUNCTIONS as u32, memory.base(), memory.end()) };
        if status == 0 { Ok(()) } else { Err(format!("Windows does not take the table of live functions (0x{status:x})")) }
    }
}
