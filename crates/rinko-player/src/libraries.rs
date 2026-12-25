//! C libraries: loading those that live code calls and the program does not
//! have yet.

use std::hash::BuildHasherDefault;
use std::io;
use std::sync::{Mutex, PoisonError};

use crate::name::{Name, NameMap};

/// Each one that live code asked for, by the text it asked with.
static KNOWN: Mutex<NameMap<Known>> = Mutex::new(NameMap::with_hasher(BuildHasherDefault::new()));

enum Known {
    /// The system's number for it.
    Loaded(usize),
    /// Why the system did not load it.
    Not(String),
}

/// Whether the system finds a library by this name alone, such as
/// `user32.dll`. Runs none of the library's code.
///
/// For Rinko, which tells the person before the program looks for it. Linux
/// can't answer without loading it: there it is always `false`.
pub fn is_found(name: &str) -> bool {
    system::is_found(name)
}

/// Loads a library: a whole path, or a name that the system looks for. The
/// library's own start code runs, as it would at the start of the program.
///
/// One that is not there is missed when a function of it is called: `why_missing`.
pub(crate) fn load(file: Name) {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    // A file that was not there can be there now.
    if !matches!(known.get(&file), Some(Known::Loaded(_))) {
        known.insert(file, system::load(&file).map_or_else(|why| Known::Not(why.to_string()), Known::Loaded));
    }
}

/// A function or a static of one of these libraries.
pub(crate) fn find(name: &str, libraries: &[Name]) -> Option<usize> {
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    libraries.iter().find_map(|library| match known.get(library)? {
        Known::Loaded(library) => system::find(*library, name),
        Known::Not(_) => None,
    })
}

/// What failed to load, to add to the text about a function that is not there.
pub(crate) fn why_missing() -> String {
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut failed: Vec<String> = known.iter().filter_map(|(file, known)| if let Known::Not(why) = known { Some(format!("\nthe system did not load `{file}`: {why}")) } else { None }).collect();
    failed.sort_unstable();
    failed.concat()
}

#[cfg(windows)]
mod system {
    use super::*;

    use std::ffi::CString;
    use std::path::Path;

    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};

    /// The names of Windows' own parts. No file has them: Windows knows which
    /// of its libraries each one is.
    const PARTS_OF_WINDOWS: [&str; 2] = ["api-ms-win-", "ext-ms-win-"];

    pub fn is_found(name: &str) -> bool {
        PARTS_OF_WINDOWS.iter().any(|start| name.to_ascii_lowercase().starts_with(start)) || open(name, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE).is_ok()
    }

    pub fn load(file: &str) -> io::Result<usize> {
        // What the library needs itself is looked for in its folder first.
        open(file, if Path::new(file).is_absolute() { LOAD_WITH_ALTERED_SEARCH_PATH } else { 0 })
    }

    pub fn find(library: usize, name: &str) -> Option<usize> {
        let name: CString = CString::new(name).ok()?;
        // SAFETY: the library stays loaded, and the name ends with a 0.
        unsafe { GetProcAddress(library as isize, name.as_ptr().cast()) }.map(|function| function as usize)
    }

    fn open(file: &str, flags: u32) -> io::Result<usize> {
        let file: Vec<u16> = file.encode_utf16().chain([0]).collect();
        // SAFETY: the name ends with a 0.
        match unsafe { LoadLibraryExW(file.as_ptr(), 0, flags) } {
            0 => Err(io::Error::last_os_error()),
            library => Ok(library as usize),
        }
    }
}

#[cfg(unix)]
mod system {
    use std::ffi::{CStr, CString};

    use super::*;

    #[cfg(target_vendor = "apple")]
    pub fn is_found(name: &str) -> bool {
        unsafe extern "C" {
            fn dlopen_preflight(path: *const libc::c_char) -> bool;
        }
        // SAFETY: the name ends with a 0.
        CString::new(name).is_ok_and(|name| unsafe { dlopen_preflight(name.as_ptr()) })
    }

    #[cfg(not(target_vendor = "apple"))]
    pub fn is_found(_name: &str) -> bool {
        false
    }

    pub fn load(file: &str) -> io::Result<usize> {
        let file: CString = CString::new(file)?;
        // SAFETY: the name ends with a 0, and so does what `dlerror` returns
        // after a failure.
        unsafe {
            let library: *mut libc::c_void = libc::dlopen(file.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
            if library.is_null() { Err(io::Error::other(CStr::from_ptr(libc::dlerror()).to_string_lossy())) } else { Ok(library.expose_provenance()) }
        }
    }

    pub fn find(library: usize, name: &str) -> Option<usize> {
        let name: CString = CString::new(name).ok()?;
        // SAFETY: the library stays loaded, and the name ends with a 0.
        let address: usize = unsafe { libc::dlsym(std::ptr::with_exposed_provenance_mut(library), name.as_ptr()) } as usize;
        (address != 0).then_some(address)
    }
}
