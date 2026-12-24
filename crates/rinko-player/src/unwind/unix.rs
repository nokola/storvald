//! Linux, Android and macOS take each function's `.eh_frame` by itself.

use std::ffi::c_void;
use std::ptr;

use crate::message::Unwind;

unsafe extern "C" {
    fn __register_frame(entry: *const c_void);
}

/// GNU's library takes a whole `.eh_frame`, up to a 0. LLVM's, on macOS and
/// Android, takes the function's entry alone.
const TAKES_WHOLE_FRAME: bool = cfg!(all(target_os = "linux", not(target_env = "musl")));

/// Never dropped: code is not freed on these systems (`threads::CAN_LOOK`).
pub struct UnwindTable;

/// The bytes that `add` wants to find beside the code of the function at this
/// address. Empty: the function has none.
pub fn data_of(unwind: &Unwind, function: usize) -> Result<Vec<u8>, String> {
    let (bytes, function_at) = match unwind {
        Unwind::None => return Ok(Vec::new()),
        Unwind::EhFrame { bytes, function_at } => (bytes, *function_at as usize),
        Unwind::Windows(_) => return Err("the unwind data is another system's".into()),
    };
    let mut frame: Vec<u8> = bytes.clone();
    let place: &mut [u8] = frame.get_mut(function_at..function_at + size_of::<usize>()).ok_or("the unwind data is broken")?;
    place.copy_from_slice(&function.to_ne_bytes());
    // A 0 ends the frame.
    frame.extend_from_slice(&[0; 4]);
    function_entry(&frame).map(|_| frame).ok_or_else(|| "the unwind data is broken".into())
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
