//! The PC's recycle bin: where a program puts what the person deletes
//! (`put`), so that they can get it back.
//!
//! ```no_run
//! use turbodot::recycle_bin;
//!
//! let level = std::path::Path::new("levels/moon.level");
//! // Asked before the question: "Delete it?", or "Delete it for good?".
//! if recycle_bin::keeps(level) {
//!     let why_not = recycle_bin::put(level).err();
//! }
//! ```

use std::path::Path;

/// What the PC calls it, for a text that names it.
pub const NAME: &str = if cfg!(windows) { "Recycle Bin" } else { "Trash" };

/// Whether what is put into the bin from `place` can be got back.
///
/// Needed before a program asks "Delete it?": where it cannot, that is for
/// good, and the question says so.
///
/// Windows has a bin on each drive that is built in, until the person turns it
/// off there ("Don't move files to the Recycle Bin"), and none on a stick, a
/// memory card or a drive of another PC.
#[cfg(windows)]
pub fn keeps(place: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
    /// `DRIVE_FIXED` of winbase.h.
    const BUILT_IN: u32 = 3;
    let place: Vec<u16> = place.as_os_str().encode_wide().chain([0]).collect();
    let (mut root, mut drive): ([u16; 260], [u16; 60]) = ([0; 260], [0; 60]);
    // SAFETY: the names that go in end with a 0, and the two that are written
    // are as long as is said.
    let is_built_in: bool = unsafe { GetVolumePathNameW(place.as_ptr(), root.as_mut_ptr(), root.len() as u32) != 0 && GetDriveTypeW(root.as_ptr()) == BUILT_IN && GetVolumeNameForVolumeMountPointW(root.as_ptr(), drive.as_mut_ptr(), drive.len() as u32) != 0 };
    let drive: String = String::from_utf16_lossy(&drive);
    is_built_in && is_bin_on(drive.trim_end_matches('\0'), number_in_registry)
}

/// Where Windows keeps a setting: for the whole PC, or for who is signed in.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    Pc,
    Person,
}

/// Whether the bin of the drive `drive` (`\\?\Volume{…}\`, as Windows names
/// it) is on. `read` gives the number a setting has.
///
/// Needed because Windows says nothing when it deletes for good on a drive
/// whose bin is off: a question would promise a file that is gone.
#[cfg(windows)]
fn is_bin_on(drive: &str, read: impl Fn(Of, &str, &str) -> Option<u32>) -> bool {
    const EXPLORER: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
    let Some(id) = drive.find('{').and_then(|from| drive[from..].find('}').map(|to| &drive[from..=from + to])) else { return false };
    let is_set = |of: Of, key: &str, name: &str| read(of, &format!("{EXPLORER}\\{key}"), name).is_some_and(|number| number != 0);
    // What who runs the PC forbids, then what the bin's own settings say.
    let is_off: bool = [Of::Pc, Of::Person].into_iter().any(|of| is_set(of, "Policies\\Explorer", "NoRecycleFiles"));
    !is_off && !is_set(Of::Person, &format!("Explorer\\BitBucket\\Volume\\{id}"), "NukeOnDelete")
}

/// The number `name` at `key` in Windows' registry. `None`: there is none.
#[cfg(windows)]
fn number_in_registry(of: Of, key: &str, name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name): (Vec<u16>, Vec<u16>) = (wide(key), wide(name));
    let root = if of == Of::Pc { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let (mut number, mut len): (u32, u32) = (0, size_of::<u32>() as u32);
    // SAFETY: both names end with a 0, and `number` has the `len` bytes said.
    let code: u32 = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut number).cast(), &mut len) };
    (code == 0).then_some(number)
}

#[cfg(not(windows))]
pub fn keeps(_place: &Path) -> bool {
    true
}

/// Why something is not in the bin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPut {
    /// The person said no to the question that Windows itself asked: the file
    /// is too large for the bin.
    SaidNo,
    /// The OS did not take it, with why, for a person to read: "another program
    /// may have it open".
    Refused(String),
}

/// Puts the file or the folder at `place` into the bin.
///
/// Windows asks first, in a window of its own, when it has to delete for good
/// after all: a file too large for the bin.
///
/// Returns why it stays where it is.
///
/// WARNING: it waits until all of it is there, seconds for a large folder: call
/// it on a thread, which wakes the window when it is done (`crate::Waker`).
#[cfg(windows)]
pub fn put(place: &Path) -> Result<(), NotPut> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW};
    // Its slashes as Windows writes them: the shell takes no other. The list
    // of names ends with an empty one.
    let from: Vec<u16> = place.as_os_str().encode_wide().map(|letter| if letter == u16::from(b'/') { u16::from(b'\\') } else { letter }).chain([0, 0]).collect();
    let mut asked: SHFILEOPSTRUCTW = SHFILEOPSTRUCTW { hwnd: 0, wFunc: FO_DELETE, pFrom: from.as_ptr(), pTo: std::ptr::null(), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT) as u16, fAnyOperationsAborted: 0, hNameMappings: std::ptr::null_mut(), lpszProgressTitle: std::ptr::null() };
    // SAFETY: `asked` and the names it points to live until the call returns.
    let code: i32 = unsafe { SHFileOperationW(&mut asked) };
    match code {
        0 if asked.fAnyOperationsAborted == 0 => Ok(()),
        0 => Err(NotPut::SaidNo),
        _ => Err(NotPut::Refused("another program may have it open".to_string())),
    }
}

#[cfg(not(windows))]
pub fn put(place: &Path) -> Result<(), NotPut> {
    trash::delete(place).map_err(|why| NotPut::Refused(why.to_string()))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Red when the temporary folder of a PC, on its own drive, is said to have
    /// no bin, or a path that is nowhere is said to have one.
    #[test]
    fn a_built_in_drive_has_a_bin() {
        // What the drive is on the PC of a test is not known: that it is asked
        // is.
        let temp: PathBuf = std::env::temp_dir();
        assert_eq!(keeps(&temp), keeps(&temp.join("not/there/yet.md")));
    }

    /// Red when a drive whose bin the person turned off is said to have one: the
    /// question then promises a file that is gone.
    #[test]
    fn a_bin_that_is_turned_off_is_none() {
        const DRIVE: &str = "\\\\?\\Volume{12ab-34}\\";
        const OF_DRIVE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\{12ab-34}";
        const OF_ALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";
        let with = |settings: &[(Of, &str, &str, u32)]| is_bin_on(DRIVE, |of, key, name| settings.iter().find(|set| (set.0, set.1, set.2) == (of, key, name)).map(|set| set.3));
        assert!(with(&[]), "a drive whose bin nobody has opened");
        assert!(with(&[(Of::Person, OF_DRIVE, "NukeOnDelete", 0)]));
        assert!(!with(&[(Of::Person, OF_DRIVE, "NukeOnDelete", 1)]));
        assert!(with(&[(Of::Person, &OF_DRIVE.replace("12ab", "99ff"), "NukeOnDelete", 1)]), "another drive's");
        for of in [Of::Pc, Of::Person] {
            assert!(!with(&[(of, OF_ALL, "NoRecycleFiles", 1)]), "{of:?}");
        }
        assert!(!is_bin_on("", |_, _, _| None), "a drive Windows has no name for");
        // The registry itself is read: a number each PC has.
        assert!(number_in_registry(Of::Pc, "Software\\Microsoft\\Windows NT\\CurrentVersion", "CurrentMajorVersionNumber").is_some_and(|number| number >= 10));
        assert_eq!(number_in_registry(Of::Person, "Software\\TurboDot\\None", "None"), None);
    }

    /// Red when a file that is nowhere is said to be in the bin.
    #[test]
    fn what_is_nowhere_is_not_in_the_bin() {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_bin_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(matches!(put(&folder.join("none.txt")), Err(NotPut::Refused(_))));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
