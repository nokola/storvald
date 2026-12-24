//! Follows the stack on Windows, by the same tables a panic goes by.

use std::ptr;

use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, IMAGE_RUNTIME_FUNCTION_ENTRY, RtlCaptureContext, RtlLookupFunctionEntry, RtlVirtualUnwind, UNW_FLAG_NHANDLER};

/// Windows wants the registers at such an address.
#[repr(align(16))]
struct Registers(CONTEXT);

/// Where each function on the stack goes on when the one below it returns,
/// innermost first.
pub fn return_addresses(max_count: usize) -> Vec<usize> {
    let mut addresses: Vec<usize> = Vec::new();
    // SAFETY: zeros are registers too, and `RtlCaptureContext` fills them.
    let mut registers: Registers = unsafe { Registers(std::mem::zeroed()) };
    // SAFETY: writes this thread's registers.
    unsafe { RtlCaptureContext(&mut registers.0) };
    while addresses.len() < max_count {
        // SAFETY: the registers are this thread's, or those of a function
        // further up its stack.
        unsafe { return_from_function(&mut registers.0) };
        if registers.0.Rip == 0 {
            break;
        }
        addresses.push(registers.0.Rip as usize);
    }
    addresses
}

/// Makes the registers what they will be when the running function returns.
unsafe fn return_from_function(registers: &mut CONTEXT) {
    let mut base: u64 = 0;
    // SAFETY: the caller's word.
    unsafe {
        let entry: *const IMAGE_RUNTIME_FUNCTION_ENTRY = RtlLookupFunctionEntry(registers.Rip, &mut base, ptr::null_mut());
        if entry.is_null() {
            // It has no unwind data because it left the stack as it was:
            // where it returns to is on top.
            registers.Rip = *ptr::with_exposed_provenance::<u64>(registers.Rsp as usize);
            registers.Rsp += 8;
            return;
        }
        let (mut handler_data, mut frame) = (ptr::null_mut(), 0);
        RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, registers.Rip, entry, registers, &mut handler_data, &mut frame, ptr::null_mut());
    }
}
