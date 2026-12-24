//! Linux, Android and macOS take each function's `.eh_frame` by itself.

use std::ffi::c_void;
use std::ptr;

use crate::memory::Memory;
use crate::message::Unwind;

unsafe extern "C" {
    fn __register_frame(entry: *const c_void);
}

/// GNU's library takes a whole `.eh_frame`, up to a 0. LLVM's, on macOS and
/// Android, takes the function's entry alone.
const TAKES_WHOLE_FRAME: bool = cfg!(all(target_os = "linux", not(target_env = "musl")));

pub struct UnwindTable;

impl UnwindTable {
    pub fn new() -> Result<UnwindTable, String> {
        Ok(UnwindTable)
    }

    /// `functions`: start, size and unwind data.
    pub fn add<'a>(&mut self, functions: impl Iterator<Item = (usize, usize, &'a Unwind)>, memory: &mut Memory) -> Result<(), String> {
        for (start, _, unwind) in functions {
            let (bytes, function_at) = match unwind {
                Unwind::None => continue,
                Unwind::EhFrame { bytes, function_at } => (bytes, *function_at as usize),
                Unwind::Windows(_) => return Err("the unwind data is another system's".into()),
            };
            let entry: usize = function_entry(bytes).filter(|_| function_at + size_of::<usize>() <= bytes.len()).ok_or("the unwind data is broken")?;
            // The 4 zero bytes behind it end the frame.
            let at: usize = memory.take_data(bytes.len() + 4, align_of::<usize>())?;
            // SAFETY: the memory is new, ours, and never freed.
            unsafe {
                let frame: *mut u8 = ptr::with_exposed_provenance_mut(at);
                ptr::copy_nonoverlapping(bytes.as_ptr(), frame, bytes.len());
                frame.add(function_at).cast::<usize>().write_unaligned(start);
                __register_frame(frame.add(if TAKES_WHOLE_FRAME { 0 } else { entry }).cast());
            }
        }
        Ok(())
    }
}

/// Where the function's entry starts. The frame is a list of entries, each
/// behind its length. The common part comes first and has a 0 after the
/// length.
fn function_entry(frame: &[u8]) -> Option<usize> {
    let word = |at: usize| Some(u32::from_ne_bytes(frame.get(at..at + 4)?.try_into().ok()?));
    let mut at: usize = 0;
    while word(at + 4)? == 0 {
        at += 4 + word(at)? as usize;
    }
    Some(at)
}
