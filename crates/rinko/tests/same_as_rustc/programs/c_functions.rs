//! C functions: each system passes arguments in its own way, those behind `...`
//! above all.
#![allow(improper_ctypes_definitions)]

use std::ffi::{CStr, c_char, c_int};

// Windows' own `ntdll.dll`, which every program has, knows a `sprintf` too, but
// no floats: the one of the library named here has to run.
#[cfg_attr(windows, link(name = "msvcrt", kind = "raw-dylib"))]
unsafe extern "C" {
    fn sprintf(to: *mut c_char, format: *const c_char, ...) -> c_int;
}

// glibc's shared library lacks it: a linker puts it into the program itself.
#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn pthread_atfork(before: Option<extern "C" fn()>, in_parent: Option<extern "C" fn()>, in_child: Option<extern "C" fn()>) -> c_int;
}

macro_rules! written {
    ($format:literal $(, $arg:expr)*) => {{
        let mut text: [c_char; 200] = [0; 200];
        let count: c_int = unsafe { sprintf(text.as_mut_ptr(), $format.as_ptr() $(, $arg)*) };
        println!("{count} {:?}", unsafe { CStr::from_ptr(text.as_ptr()) });
    }};
}

trait Page {
    fn name(&self) -> &str;
}

struct Home(String);

impl Page for Home {
    fn name(&self) -> &str {
        &self.0
    }
}

/// An address and a table, both not null.
extern "C" fn close(page: Box<dyn Page>, names: Box<[u8]>) -> usize {
    page.name().len() + names.len()
}

fn main() {
    println!("{}", close(Box::new(Home("home".into())), Box::new([1, 2, 3])));
    written!(c"none");
    written!(c"%d", -7);
    written!(c"%s is %u and %x", c"it".as_ptr(), 4_000_000_000_u32, 255);
    // More than there are registers for.
    written!(c"%d %d %d %d %d %d %d %s %d %d", 1, 2, 3, 4, 5, 6, 7, c"eight".as_ptr(), 9, 10);
    #[cfg(unix)]
    written!(c"%d %lld %d", 1, i64::MIN, 2);
    written!(c"%d %.2f %s %g", 1, 2.5_f64, c"three".as_ptr(), 1e9_f64);
    // More than there are registers for numbers.
    written!(c"%d %d %d %d %d %d %d %.1f %.1f %.1f", 1, 2, 3, 4, 5, 6, 7, 0.5_f64, 1.5_f64, -2.5_f64);
    #[cfg(target_os = "linux")]
    println!("{}", unsafe { pthread_atfork(None, None, None) });
    // Through a pointer.
    let by_address: unsafe extern "C" fn(*mut c_char, *const c_char, ...) -> c_int = sprintf;
    let mut text: [c_char; 200] = [0; 200];
    unsafe { std::hint::black_box(by_address)(text.as_mut_ptr(), c"%.3f and %d".as_ptr(), 0.125_f64, 8) };
    println!("{:?}", unsafe { CStr::from_ptr(text.as_ptr()) });
}
