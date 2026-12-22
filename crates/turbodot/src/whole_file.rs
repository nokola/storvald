//! A file written whole or not at all (`write_whole`), and one the disk is
//! asked to hold soon (`flush_soon`).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::mpsc::{self, Sender};

/// Writes `contents` into `file`, whole or not at all, and makes the folder it
/// lies in when there is none.
///
/// Needed for what a program keeps between runs (its settings): one that ends
/// in the middle of `std::fs::write` leaves half a file, and starts as new the
/// next time. This writes a file beside `file` first (its name and `.new`),
/// which then takes its place.
///
/// The disk holds it a moment later (`flush_soon`): the call does not wait for
/// that. A power cut within that moment can still lose it.
///
/// Gotcha: two programs that write the same `file` at the same moment write
/// the same file beside it.
pub fn write_whole(file: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    if let Some(folder) = file.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    let mut name: std::ffi::OsString = file.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_owned();
    name.push(".new");
    let beside: PathBuf = file.with_file_name(name);
    std::fs::write(&beside, contents)?;
    std::fs::rename(&beside, file).inspect_err(|_| _ = std::fs::remove_file(&beside))?;
    flush_soon(file);
    Ok(())
}

/// Has a thread ask the disk to hold what was written into `file`, now.
///
/// Needed because an OS keeps what is written in its memory for up to half a
/// minute: after a power cut Windows has the file with its new length, and
/// zeros in it. The disk takes 4 to 7 ms for one file on a PC with an SSD, so
/// the frame does not wait for it.
///
/// Returns at once. A file that is gone by then is passed over.
pub fn flush_soon(file: &Path) {
    static FILES: LazyLock<Option<Sender<PathBuf>>> = LazyLock::new(|| {
        let (to_disk, files) = mpsc::channel::<PathBuf>();
        let work = move || {
            for file in files {
                let _ = std::fs::File::options().write(true).open(file).and_then(|file| file.sync_all());
            }
        };
        std::thread::Builder::new().name("turbodot-flush".to_string()).spawn(work).ok().map(|_| to_disk)
    });
    if let Some(files) = FILES.as_ref() {
        let _ = files.send(file.to_path_buf());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a write that fails leaves something beside the file, or what
    /// was there is gone.
    #[test]
    fn a_file_is_written_whole_or_not_at_all() {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_whole_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let file: PathBuf = folder.join("deep/settings.json");
        write_whole(&file, "one").expect("its folders are made");
        write_whole(&file, "two").expect("in its place");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
        // A folder of that name: nothing takes its place.
        let taken: PathBuf = folder.join("taken");
        std::fs::create_dir_all(taken.join("inside")).unwrap();
        assert!(write_whole(&taken, "three").is_err());
        let left: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(left.len() == 2 && taken.join("inside").is_dir(), "{left:?}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
