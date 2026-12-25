//! The memory of a program that has Rinko in it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, Ordering};

use mimalloc::MiMalloc;

/// For the program's `#[global_allocator]`: the system's memory, and mimalloc's
/// from `program::start` on.
///
/// Needed because Rinko reads a project faster with mimalloc, while a window
/// such as Storvald's gains nothing by it and holds more memory.
pub struct Memory;

/// Whether new memory comes from mimalloc.
static IS_MIMALLOC_USED: AtomicBool = AtomicBool::new(false);

/// Has `Memory` take from mimalloc from here on.
pub(crate) fn use_mimalloc() {
    IS_MIMALLOC_USED.store(true, Ordering::Relaxed);
}

/// Gives the system what was freed. Needed because mimalloc holds on to it,
/// hundreds of MB after a first round, and gives nothing back while the program
/// waits.
pub(crate) fn give_back() {
    mimalloc::collect(true);
}

/// Whether mimalloc gave the memory at `pointer`: what came before `use_mimalloc`
/// is the system's, and goes back to it.
fn is_mimallocs(pointer: *mut u8) -> bool {
    // SAFETY: it looks the address up in a table of its own, and reads nothing
    // there.
    IS_MIMALLOC_USED.load(Ordering::Relaxed) && unsafe { mimalloc::sys::mi_any_heap_contains(pointer.cast()) }
}

// SAFETY: each call goes to one of two allocators as it came, and memory goes
// back to the one that gave it (`is_mimallocs`).
unsafe impl GlobalAlloc for Memory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        match IS_MIMALLOC_USED.load(Ordering::Relaxed) {
            true => unsafe { MiMalloc.alloc(layout) },
            false => unsafe { System.alloc(layout) },
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        match IS_MIMALLOC_USED.load(Ordering::Relaxed) {
            true => unsafe { MiMalloc.alloc_zeroed(layout) },
            false => unsafe { System.alloc_zeroed(layout) },
        }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        match is_mimallocs(pointer) {
            true => unsafe { MiMalloc.dealloc(pointer, layout) },
            false => unsafe { System.dealloc(pointer, layout) },
        }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        match is_mimallocs(pointer) {
            true => unsafe { MiMalloc.realloc(pointer, layout, new_size) },
            false => unsafe { System.realloc(pointer, layout, new_size) },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when memory goes back to the allocator that did not give it: Rinko
    /// inside Storvald would crash as it starts.
    #[test]
    fn each_allocator_takes_back_what_it_gave() {
        let small: Layout = Layout::from_size_align(48, 8).unwrap();
        // SAFETY: the size is not 0, and each block is freed once, with its layout.
        unsafe {
            let of_system: *mut u8 = Memory.alloc(small);
            use_mimalloc();
            let of_mimalloc: *mut u8 = Memory.alloc_zeroed(small);
            assert_eq!([is_mimallocs(of_system), is_mimallocs(of_mimalloc)], [false, true]);
            of_system.write(7);
            let grown: *mut u8 = Memory.realloc(of_system, small, 4096);
            assert_eq!((is_mimallocs(grown), grown.read(), of_mimalloc.read()), (false, 7, 0));
            Memory.dealloc(grown, Layout::from_size_align(4096, 8).unwrap());
            Memory.dealloc(of_mimalloc, small);
        }
    }
}
