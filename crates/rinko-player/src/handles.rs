//! What the programs that this one starts must not get.

/// Has a started program that gets an input and an output of its own not get
/// this one's beside them. `Stdio::inherit` still hands them on.
///
/// Needed on Windows, where a started program gets a copy of many of the
/// handles this one has. A pipe ends for its other side when the last program
/// that has it is gone: with a server started in between, minutes after this
/// program.
pub fn keep_own_pipes() {
    #[cfg(windows)]
    {
        use std::io;
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        for handle in [io::stdin().as_raw_handle(), io::stdout().as_raw_handle(), io::stderr().as_raw_handle()] {
            // SAFETY: it changes nothing but who gets the handle. An error: it
            // is no handle, as the output of a program with none.
            unsafe { SetHandleInformation(handle as _, HANDLE_FLAG_INHERIT, 0) };
        }
    }
}
