//! Stops each thread for the few microseconds it takes to read its stack, as
//! garbage collectors do.

use std::{ptr, slice};

use libc::{integer_t, kern_return_t, mach_port_t, natural_t};

// The kernel's own interface. `libc` has it only in part, and marks some of that
// as out of date.
unsafe extern "C" {
    static mach_task_self_: mach_port_t;
    fn thread_suspend(thread: mach_port_t) -> kern_return_t;
    fn thread_resume(thread: mach_port_t) -> kern_return_t;
    fn thread_get_state(thread: mach_port_t, flavor: integer_t, state: *mut natural_t, count: *mut natural_t) -> kern_return_t;
}

/// Which registers to ask for, how many there are, and which one says where the
/// stack is: `ARM_THREAD_STATE64` with `sp`, `x86_THREAD_STATE64` with `rsp`.
const REGISTERS: (integer_t, usize, usize) = if cfg!(target_arch = "aarch64") { (6, 34, 31) } else { (4, 21, 7) };

/// Only asked for where code is freed.
pub fn own_stack(_look: &mut dyn FnMut(&[usize])) -> bool {
    false
}

/// Shows `look` the registers and the stack of every other thread. Returns
/// whether there was none it could not read.
///
/// WARNING: `look` runs while another thread stands still, maybe with a lock
/// in its hands. It must not allocate, print or lock.
pub fn other_stacks(look: &mut dyn FnMut(&[usize])) -> bool {
    // SAFETY: the list has `count` threads, and is given back as large as it
    // came.
    unsafe {
        let program: mach_port_t = mach_task_self_;
        let (mut threads, mut count): (*mut mach_port_t, natural_t) = (ptr::null_mut(), 0);
        if libc::task_threads(program, &mut threads, &mut count) != libc::KERN_SUCCESS {
            return false;
        }
        let own: mach_port_t = libc::pthread_mach_thread_np(libc::pthread_self());
        let all: &[mach_port_t] = slice::from_raw_parts(threads, count as usize);
        let has_read_all: bool = all.iter().filter(|thread| **thread != own).filter(|thread| !look_at_other(**thread, look)).count() == 0;
        libc::vm_deallocate(program, threads as libc::vm_address_t, size_of_val(all));
        has_read_all
    }
}

/// # Safety
///
/// `thread` is one of this program, and not this one.
unsafe fn look_at_other(thread: mach_port_t, look: &mut dyn FnMut(&[usize])) -> bool {
    let (flavor, count, stack): (integer_t, usize, usize) = REGISTERS;
    // SAFETY: the thread is let go again in any case, and its stack is only
    // read while it stands still.
    unsafe {
        // Before it stands still: this one takes a lock.
        let known: libc::pthread_t = libc::pthread_from_mach_thread_np(thread);
        if known == 0 {
            // The system made it without a stack of a program's thread, or it
            // has ended.
            return true;
        }
        let end: usize = libc::pthread_get_stackaddr_np(known).expose_provenance();
        if thread_suspend(thread) != libc::KERN_SUCCESS {
            return true;
        }
        let mut registers: [usize; 34] = [0; 34];
        let mut halves: natural_t = count as natural_t * 2;
        let is_read: bool = thread_get_state(thread, flavor, registers.as_mut_ptr().cast(), &mut halves) == libc::KERN_SUCCESS;
        let start: usize = registers[stack];
        if is_read {
            look(&registers[..count]);
            if start < end && start.is_multiple_of(size_of::<usize>()) {
                look(slice::from_raw_parts(ptr::with_exposed_provenance(start), (end - start) / size_of::<usize>()));
            }
        }
        thread_resume(thread);
        is_read
    }
}
