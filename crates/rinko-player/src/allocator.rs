//! The allocator of a program whose live code may have a `#[global_allocator]`
//! of its own, as a test that counts allocations has.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, UnsafeCell};
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The system's, until live code brings another one (`Change::allocator`).
///
/// WARNING: memory goes back to the allocator it came from. What the program
/// took before the live one came is in `EARLY`, and never given back.
pub struct Allocator;

/// The program's own.
struct Live(&'static dyn GlobalAlloc);

// SAFETY: it is a static of the program, which all threads use.
unsafe impl Send for Live {}
unsafe impl Sync for Live {}

static LIVE: OnceLock<Live> = OnceLock::new();

/// Room for what the program takes before a live allocator can be there: its
/// start, and the change that brings the allocator. Pages that nobody touches
/// take no memory.
const EARLY_BYTES: usize = 16 << 20;

#[repr(align(4096))]
struct Early(UnsafeCell<[u8; EARLY_BYTES]>);

// SAFETY: `take_early` gives each part of it away once.
unsafe impl Sync for Early {}

static EARLY: Early = Early(UnsafeCell::new([0; EARLY_BYTES]));

/// How much of `EARLY` is taken. More than there is: all other memory is the
/// system's from then on, and no live allocator can come any more.
static EARLY_TAKEN: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static WANTS_SYSTEM: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work` with memory of the system alone.
///
/// Needed for what the player does while a live allocator runs: that one would
/// be called from within itself, without end. `work` has to give back all it
/// takes, or keep it for use in here.
pub fn with_system<R>(work: impl FnOnce() -> R) -> R {
    let before: bool = WANTS_SYSTEM.replace(true);
    let done: R = work();
    WANTS_SYSTEM.set(before);
    done
}

/// Ends the use of `EARLY`: this program has no allocator of its own.
pub fn stay_with_system() {
    EARLY_TAKEN.fetch_max(EARLY_BYTES + 1, Ordering::Relaxed);
}

/// Takes memory from `live` from now on. An error: too much is the system's
/// already.
pub fn use_live(live: &'static dyn GlobalAlloc) -> Result<(), String> {
    let too_late = || Err("the program's `#[global_allocator]` comes too late".into());
    if EARLY_TAKEN.load(Ordering::Relaxed) > EARLY_BYTES {
        return too_late();
    }
    LIVE.set(Live(live)).map_err(|_| "the program has two allocators".to_string())?;
    if EARLY_TAKEN.swap(EARLY_BYTES, Ordering::Release) > EARLY_BYTES { too_late() } else { Ok(()) }
}

/// `None`: there is no room, or no need any more.
fn take_early(layout: Layout) -> Option<*mut u8> {
    let mut taken: usize = EARLY_TAKEN.load(Ordering::Relaxed);
    loop {
        if taken >= EARLY_BYTES {
            return None;
        }
        let start: usize = taken.next_multiple_of(layout.align());
        let end: usize = start.checked_add(layout.size())?;
        // What is too large ends the use of it: `EARLY_BYTES` alone would say
        // that a live allocator may still come.
        let is_in: bool = end < EARLY_BYTES && layout.align() <= align_of::<Early>();
        match EARLY_TAKEN.compare_exchange_weak(taken, if is_in { end } else { EARLY_BYTES + 1 }, Ordering::Relaxed, Ordering::Relaxed) {
            // SAFETY: inside of `EARLY`.
            Ok(_) => return is_in.then(|| unsafe { EARLY.0.get().cast::<u8>().add(start) }),
            Err(now) => taken = now,
        }
    }
}

fn is_early(place: *mut u8) -> bool {
    place.addr().wrapping_sub(EARLY.0.get().addr()) < EARLY_BYTES
}

/// Whose memory a new piece is.
fn current() -> &'static dyn GlobalAlloc {
    match LIVE.get() {
        Some(live) if !WANTS_SYSTEM.get() => live.0,
        _ => &System,
    }
}

// SAFETY: each piece is the system's, the live allocator's or a part of `EARLY`
// that nobody else gets, and goes back where it came from.
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's.
        take_early(layout).unwrap_or_else(|| unsafe { current().alloc(layout) })
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's. `EARLY` is zeros where nobody has written.
        take_early(layout).unwrap_or_else(|| unsafe { current().alloc_zeroed(layout) })
    }

    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        if !is_early(place) {
            // SAFETY: the caller's.
            unsafe { current().dealloc(place, layout) };
        }
    }

    unsafe fn realloc(&self, place: *mut u8, layout: Layout, new_bytes: usize) -> *mut u8 {
        // SAFETY: the caller's. The new piece is as large as what is copied.
        unsafe {
            if !is_early(place) {
                return current().realloc(place, layout, new_bytes);
            }
            let new: *mut u8 = self.alloc(Layout::from_size_align_unchecked(new_bytes, layout.align()));
            if !new.is_null() {
                ptr::copy_nonoverlapping(place, new, layout.size().min(new_bytes));
            }
            new
        }
    }
}
