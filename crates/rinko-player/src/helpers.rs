//! Functions live code calls by name, because Rust source can't say what they
//! do or because the program must have one copy of them.

use std::alloc::{self, GlobalAlloc, Layout, System};
use std::any::Any;
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use crate::compiled::Found;
use crate::{allocator, missing, own_start, panics, stop};

/// Functions of std that live code must not call as they were compiled: its
/// path, and the helper that takes its place.
///
/// Rinko answers with the helper where live code asks for the function.
pub const REPLACED: [(&str, &str); 4] = [
    ("std::env::current_exe", "rinko_current_exe"),
    ("std::panicking::catch_unwind::cleanup", "rinko_caught"),
    ("std::panicking::set_hook", "rinko_set_hook"),
    ("std::panicking::take_hook", "rinko_take_hook"),
];

/// A helper by its name.
pub fn find(name: &str) -> Option<Found> {
    let function: *const () = match name {
        "rinko_alloc" => rinko_alloc as *const (),
        "rinko_alloc_zeroed" => rinko_alloc_zeroed as *const (),
        "rinko_dealloc" => rinko_dealloc as *const (),
        "rinko_realloc" => rinko_realloc as *const (),
        "rinko_catch" => rinko_catch as *const (),
        "rinko_caught" => rinko_caught as *const (),
        "rinko_before_main" => rinko_before_main as *const (),
        "rinko_current_exe" => own_start::rinko_current_exe as *const (),
        "rinko_set_hook" => panics::rinko_set_hook as *const (),
        "rinko_take_hook" => panics::rinko_take_hook as *const (),
        "rinko_thread_local" => rinko_thread_local as *const (),
        "rinko_stopped" => stop::rinko_stopped as *const (),
        "rinko_refused" => rinko_refused as *const (),
        "rinko_i128_as_f32" => rinko_i128_as_f32 as *const (),
        "rinko_i128_as_f64" => rinko_i128_as_f64 as *const (),
        "rinko_u128_as_f32" => rinko_u128_as_f32 as *const (),
        "rinko_u128_as_f64" => rinko_u128_as_f64 as *const (),
        "rinko_f64_as_i128" => rinko_f64_as_i128 as *const (),
        "rinko_f64_as_u128" => rinko_f64_as_u128 as *const (),
        #[cfg(all(unix, target_arch = "x86_64"))]
        "rinko_call_with_floats" => rinko_call_with_floats as *const (),
        "memcpy" => memcpy as *const (),
        "memmove" => memmove as *const (),
        "memset" => memset as *const (),
        "memcmp" => memcmp as *const (),
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        "pthread_atfork" => pthread_atfork as *const (),
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        "atexit" => atexit as *const (),
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        "at_quick_exit" => at_quick_exit as *const (),
        "rinko_stop" => return Some(Found { address: &raw const stop::rinko_stop as usize, is_function: false }),
        _ => return None,
    };
    Some(Found { address: function as usize, is_function: true })
}

unsafe extern "C" {
    fn memcpy(to: *mut c_void, from: *const c_void, count: usize) -> *mut c_void;
    fn memmove(to: *mut c_void, from: *const c_void, count: usize) -> *mut c_void;
    fn memset(to: *mut c_void, byte: c_int, count: usize) -> *mut c_void;
    fn memcmp(left: *const c_void, right: *const c_void, count: usize) -> c_int;
}

// A linker puts these into each program itself: glibc's shared library does not
// have them, so nobody finds them there by name. `rand` calls the first.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    fn pthread_atfork(before: Option<unsafe extern "C" fn()>, in_parent: Option<unsafe extern "C" fn()>, in_child: Option<unsafe extern "C" fn()>) -> c_int;
    fn atexit(at_end: extern "C" fn()) -> c_int;
    fn at_quick_exit(at_end: extern "C" fn()) -> c_int;
}

// ---- numbers of 128 bits from and to floats
//
// Needed because the C functions for that differ. For a float that is too large
// those of Linux's libgcc give any number, where Rust gives the largest. And each
// system hands an `i128` over in another way: so it goes by its address here.
//
// SAFETY, for all six: live code gives the address of one on its stack.

unsafe extern "C" fn rinko_i128_as_f32(number: *const i128) -> f32 {
    unsafe { *number as f32 }
}

unsafe extern "C" fn rinko_i128_as_f64(number: *const i128) -> f64 {
    unsafe { *number as f64 }
}

unsafe extern "C" fn rinko_u128_as_f32(number: *const u128) -> f32 {
    unsafe { *number as f32 }
}

unsafe extern "C" fn rinko_u128_as_f64(number: *const u128) -> f64 {
    unsafe { *number as f64 }
}

unsafe extern "C" fn rinko_f64_as_i128(number: f64, to: *mut i128) {
    unsafe { *to = number as i128 }
}

unsafe extern "C" fn rinko_f64_as_u128(number: f64, to: *mut u128) {
    unsafe { *to = number as u128 }
}

// ---- the start

/// `run` calls what a system runs before `main`, where a linker made the program.
/// Only the first call has it run: of several tests that start at once the others
/// wait until it is done.
extern "C-unwind" fn rinko_before_main(run: extern "C-unwind" fn()) {
    static DONE: Once = Once::new();
    DONE.call_once_force(|before| match before.is_poisoned() {
        true => panic!("a function that runs before `main` panicked"),
        false => run(),
    });
}

// ---- memory: the program's own allocator, so that a value made by live code
// can be freed by compiled code

unsafe extern "C" fn rinko_alloc(size: usize, align: usize) -> *mut u8 {
    // SAFETY: the caller asks as it would ask `alloc::alloc`.
    unsafe { alloc::alloc(Layout::from_size_align_unchecked(size, align)) }
}

unsafe extern "C" fn rinko_alloc_zeroed(size: usize, align: usize) -> *mut u8 {
    // SAFETY: as in `rinko_alloc`.
    unsafe { alloc::alloc_zeroed(Layout::from_size_align_unchecked(size, align)) }
}

unsafe extern "C" fn rinko_dealloc(at: *mut u8, size: usize, align: usize) {
    // SAFETY: as in `rinko_alloc`.
    unsafe { alloc::dealloc(at, Layout::from_size_align_unchecked(size, align)) }
}

unsafe extern "C" fn rinko_realloc(at: *mut u8, old_size: usize, align: usize, new_size: usize) -> *mut u8 {
    // SAFETY: as in `rinko_alloc`.
    unsafe { alloc::realloc(at, Layout::from_size_align_unchecked(old_size, align), new_size) }
}

// ---- panics

/// What a caught panic carried, on its way from `rinko_catch` to
/// `rinko_caught`.
type Payload = Option<Box<dyn Any + Send>>;

/// Calls `call(data)`. When that panics, calls `caught(data, payload)` and
/// returns 1.
///
/// This is the intrinsic `core::intrinsics::catch_unwind`, which stable Rust
/// can't call. Who does what when live code catches a panic:
///
/// - `std::panicking::catch_unwind`, with its `do_call` and `do_catch`, is
///   generic: Rinko makes it from std's source, and calls this where the
///   source has the intrinsic.
/// - This catches with the compiled `catch_unwind` of std. That one has
///   already taken the payload out of the system's exception, and counted the
///   panic as over.
/// - `do_catch` hands `payload` to `std::panicking::catch_unwind::cleanup`,
///   which is not generic. The compiled one would take an exception and count
///   once more. So `rinko_caught` takes its place (`REPLACED`).
#[expect(improper_ctypes_definitions, reason = "both functions are Rust's, and so is everything that calls this")]
unsafe extern "C-unwind" fn rinko_catch(call: unsafe fn(*mut u8), data: *mut u8, caught: unsafe fn(*mut u8, *mut u8)) -> i32 {
    // SAFETY: `data` is what `call` takes.
    match panic::catch_unwind(AssertUnwindSafe(|| unsafe { call(data) })) {
        Ok(()) => 0,
        Err(payload) => {
            let mut payload: Payload = Some(payload);
            // SAFETY: `caught` hands the payload to `rinko_caught`.
            unsafe { caught(data, (&raw mut payload).cast()) };
            1
        }
    }
}

/// Takes what the panic carried out of `rinko_catch`'s payload.
unsafe fn rinko_caught(payload: *mut u8) -> Box<dyn Any + Send + 'static> {
    // SAFETY: only `rinko_catch` makes a payload, and it waits for us.
    let payload: &mut Payload = unsafe { &mut *payload.cast() };
    payload.take().expect("a panic's payload is taken once")
}

/// Live code came to a function Rinko could not make: `text` says why.
unsafe extern "C-unwind" fn rinko_refused(text: *const u8, length: usize) -> ! {
    // SAFETY: Rinko wrote the text into the code's data.
    let text: &[u8] = unsafe { std::slice::from_raw_parts(text, length) };
    panic!("{}", String::from_utf8_lossy(text))
}

/// Whether a panic at this place in the source is a helper's, which speaks for
/// the live function that called it.
pub fn is_helper(file: &str) -> bool {
    file == file!() || stop::is_own_file(file) || missing::is_own_file(file)
}

// ---- calls that Cranelift does not know

/// Calls a C function with `...` that gets floats. Its address is in the last of
/// the 8 registers for floats, the arguments are where the function wants them.
///
/// Needed because C has to be told in `al` how many of these registers have
/// something, and Cranelift can't do that. More than there are does no harm:
/// the function saves those that nobody filled, and never looks at them.
#[cfg(all(unix, target_arch = "x86_64"))]
#[unsafe(naked)]
unsafe extern "C" fn rinko_call_with_floats() {
    std::arch::naked_asm!("movq r11, xmm7", "mov eax, 8", "jmp r11")
}

// ---- thread-locals

/// By descriptor: this thread's copy.
type Copies = HashMap<usize, *mut u8>;

thread_local! {
    // A plain pointer has no destructor, so the copies can still be found by
    // the destructors that run as the thread ends.
    static COPIES: Cell<*mut Copies> = const { Cell::new(std::ptr::null_mut()) };
}

/// Whether this thread has used the `#[thread_local]` static with its descriptor
/// at this address.
pub fn has_copy(about: usize) -> bool {
    // SAFETY: only this thread has the map, and the borrow ends here.
    !COPIES.get().is_null() && unsafe { (*COPIES.get()).contains_key(&about) }
}

/// This thread's copy of a `#[thread_local]` static. `about`: its size, its
/// alignment, and the `extern "C" fn(*mut u8)` that fills a new copy.
///
/// Never freed: a destructor std runs as the thread ends may still read it.
unsafe extern "C-unwind" fn rinko_thread_local(about: *const [usize; 3]) -> *mut u8 {
    if COPIES.get().is_null() {
        COPIES.set(allocator::with_system(|| Box::into_raw(Box::default())));
    }
    // SAFETY: only this thread has the map, and no borrow of it lasts while
    // `fill` runs, which may come back here.
    if let Some(copy) = unsafe { (*COPIES.get()).get(&about.addr()) } {
        return *copy;
    }
    // SAFETY: `about` is a descriptor Rinko wrote.
    unsafe {
        let [size, align, fill] = *about;
        let fill: extern "C-unwind" fn(*mut u8) = std::mem::transmute(fill);
        let copy: *mut u8 = System.alloc_zeroed(Layout::from_size_align_unchecked(size.max(1), align));
        assert!(!copy.is_null(), "no memory for a thread-local");
        fill(copy);
        // A live allocator that asks for a thread-local is not asked for the
        // memory of it.
        allocator::with_system(|| (*COPIES.get()).insert(about.addr(), copy));
        copy
    }
}
