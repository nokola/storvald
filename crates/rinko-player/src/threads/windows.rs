//! Stops each thread for the few microseconds it takes to read its stack, as
//! garbage collectors do.

use std::{mem, ptr, slice};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_FULL_AMD64, GetThreadContext, RtlCaptureContext};
use windows_sys::Win32::System::Diagnostics::ProcessSnapshotting::{HPSS, HPSSWALK, PSS_CAPTURE_THREADS, PSS_THREAD_ENTRY, PSS_WALK_THREADS, PssCaptureSnapshot, PssFreeSnapshot, PssWalkMarkerCreate, PssWalkMarkerFree, PssWalkSnapshot};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, VirtualQuery};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT, THREAD_SUSPEND_RESUME, THREAD_SYNCHRONIZE, WaitForSingleObject};

/// Windows wants the registers at such an address.
#[repr(align(16))]
struct Registers(CONTEXT);

/// Shows `look` the registers and the stack of this thread, in pieces. Returns
/// whether it could read them.
pub fn own_stack(look: &mut dyn FnMut(&[usize])) -> bool {
    let mut registers: Registers = zeroed_registers();
    // SAFETY: writes this thread's registers.
    unsafe { RtlCaptureContext(&mut registers.0) };
    // SAFETY: this function's own frame is on the stack until it returns.
    unsafe { look_at(&registers.0, look) }
}

/// The same with every other thread of the program. Returns whether there was
/// none it could not read.
///
/// WARNING: `look` runs while another thread stands still, maybe with a lock
/// in its hands. It must not allocate, print or lock.
pub fn other_stacks(look: &mut dyn FnMut(&[usize])) -> bool {
    other_threads().is_some_and(|threads| threads.into_iter().filter(|thread| !look_at_other(*thread, look)).count() == 0)
}

fn zeroed_registers() -> Registers {
    // SAFETY: they are numbers, for which 0 is a value.
    unsafe { mem::zeroed() }
}

/// The numbers of this program's other threads. `None`: Windows does not say.
///
/// From a snapshot of this process alone: the better known list of threads is
/// the whole computer's, and takes 50 ms.
fn other_threads() -> Option<Vec<u32>> {
    // SAFETY: both handles are given back, and `entry` is as long as is said.
    unsafe {
        let program: HANDLE = GetCurrentProcess();
        let (mut snapshot, mut place): (HPSS, HPSSWALK) = (0, 0);
        if PssCaptureSnapshot(program, PSS_CAPTURE_THREADS, 0, &mut snapshot) != ERROR_SUCCESS {
            return None;
        }
        let mut threads: Vec<u32> = Vec::new();
        let mut status: u32 = PssWalkMarkerCreate(ptr::null(), &mut place);
        while status == ERROR_SUCCESS {
            let mut entry: PSS_THREAD_ENTRY = mem::zeroed();
            status = PssWalkSnapshot(snapshot, PSS_WALK_THREADS, place, (&raw mut entry).cast(), size_of::<PSS_THREAD_ENTRY>() as u32);
            if status == ERROR_SUCCESS && entry.ThreadId != GetCurrentThreadId() {
                threads.push(entry.ThreadId);
            }
        }
        PssWalkMarkerFree(place);
        PssFreeSnapshot(program, snapshot);
        (status == ERROR_NO_MORE_ITEMS).then_some(threads)
    }
}

fn look_at_other(thread: u32, look: &mut dyn FnMut(&[usize])) -> bool {
    let mut registers: Registers = zeroed_registers();
    registers.0.ContextFlags = CONTEXT_FULL_AMD64;
    // SAFETY: the thread is let go again in any case, and its stack is only
    // read while it stands still.
    unsafe {
        let thread: HANDLE = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_SYNCHRONIZE, 0, thread);
        if thread == 0 {
            // It ended a moment ago.
            return GetLastError() == ERROR_INVALID_PARAMETER;
        }
        let could_look: bool = SuspendThread(thread) != u32::MAX && {
            let could_look: bool = GetThreadContext(thread, &mut registers.0) != 0 && look_at(&registers.0, look);
            ResumeThread(thread);
            could_look
        };
        let has_ended: bool = !could_look && WaitForSingleObject(thread, 0) == WAIT_OBJECT_0;
        CloseHandle(thread);
        could_look || has_ended
    }
}

/// Shows a thread's registers, and its stack from where it is now.
///
/// # Safety
///
/// The thread stands still, or is this one.
unsafe fn look_at(registers: &CONTEXT, look: &mut dyn FnMut(&[usize])) -> bool {
    // SAFETY: the registers are numbers, all of them.
    look(unsafe { slice::from_raw_parts(ptr::from_ref(registers).cast(), size_of::<CONTEXT>() / size_of::<usize>()) });
    let mut at: usize = registers.Rsp as usize & !(size_of::<usize>() - 1);
    let mut stack: usize = 0;
    loop {
        // SAFETY: zeros are a value of this type.
        let mut piece: MEMORY_BASIC_INFORMATION = unsafe { mem::zeroed() };
        // SAFETY: asks about an address, whatever is there.
        if unsafe { VirtualQuery(ptr::without_provenance(at), &mut piece, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            return false;
        }
        // The stack is one allocation, up to its end. What comes behind it is
        // something else.
        let is_first: bool = stack == 0;
        if is_first {
            stack = piece.AllocationBase as usize;
        }
        if piece.AllocationBase as usize != stack || piece.State != MEM_COMMIT {
            return !is_first;
        }
        let end: usize = piece.BaseAddress as usize + piece.RegionSize;
        if piece.Protect & PAGE_GUARD == 0 {
            // SAFETY: the piece is in use, can be read, and nobody writes it.
            look(unsafe { slice::from_raw_parts(ptr::with_exposed_provenance(at), (end - at) / size_of::<usize>()) });
        }
        at = end;
    }
}
