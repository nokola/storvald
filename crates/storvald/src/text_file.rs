//! A text file as a page types in it: what its bytes say and how they say
//! it, so a save changes what was typed and nothing else (the mark before
//! the first letter, UTF-16, line ends), and a save that is whole or not
//! at all.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// How much of a file is looked at to tell text from anything else.
const LOOKED_AT_BYTES: usize = 8 * 1024;

/// How a file writes its letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    #[default]
    Utf8,
    /// UTF-8 with the mark some programs put before it (`EF BB BF`).
    Utf8WithMark,
    /// UTF-16 that says so in its first two bytes, as Windows' own programs
    /// write it.
    Utf16LittleEnd,
    /// The same, each letter's two bytes the other way round.
    Utf16BigEnd,
}

impl Encoding {
    /// `text` as a file holds it.
    fn bytes_of(self, text: &str) -> Vec<u8> {
        match self {
            Encoding::Utf8 => text.as_bytes().to_vec(),
            Encoding::Utf8WithMark => [b"\xEF\xBB\xBF", text.as_bytes()].concat(),
            Encoding::Utf16LittleEnd => [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
            Encoding::Utf16BigEnd => [0xFE, 0xFF].into_iter().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect(),
        }
    }
}

/// When a file was written last and how long it is: another program wrote it
/// when one of the two is another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    modified: Option<SystemTime>,
    length: u64,
}

impl Stamp {
    /// The stamp of the file at `path`. `None`: there is none.
    pub fn of(path: &Path) -> Option<Stamp> {
        let is: std::fs::Metadata = std::fs::metadata(path).ok().filter(|is| is.is_file())?;
        Some(Stamp { modified: is.modified().ok(), length: is.len() })
    }
}

/// The text of a file, as it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextFile {
    pub text: String,
    pub encoding: Encoding,
    /// Written again, the text gives the file's own bytes.
    ///
    /// False for letters that are no UTF-8 (a text in an old code page): they
    /// show as `�`, and a save would write that in their place.
    pub is_exact: bool,
}

impl TextFile {
    /// `bytes` as text, when they are text: UTF-8, or UTF-16 that says so in
    /// its first two bytes.
    ///
    /// Needed by what a file holds, not by its name: `LICENSE` and
    /// `.gitignore` have no ending that says it. A byte 0 among the first says
    /// no text, as git tells the two apart.
    pub fn of(mut bytes: Vec<u8>) -> Option<TextFile> {
        let utf_16 = |encoding: Encoding, read: fn([u8; 2]) -> u16| {
            let text: String = String::from_utf16_lossy(&bytes[2..].as_chunks::<2>().0.iter().map(|pair| read(*pair)).collect::<Vec<u16>>());
            let is_exact: bool = encoding.bytes_of(&text) == bytes;
            TextFile { text, encoding, is_exact }
        };
        match bytes.as_slice() {
            [0xFF, 0xFE, ..] => return Some(utf_16(Encoding::Utf16LittleEnd, u16::from_le_bytes)),
            [0xFE, 0xFF, ..] => return Some(utf_16(Encoding::Utf16BigEnd, u16::from_be_bytes)),
            _ => {}
        }
        if bytes[..bytes.len().min(LOOKED_AT_BYTES)].contains(&0) {
            return None;
        }
        // The mark is no letter of the text.
        let encoding: Encoding = if bytes.starts_with(b"\xEF\xBB\xBF") { Encoding::Utf8WithMark } else { Encoding::Utf8 };
        if encoding == Encoding::Utf8WithMark {
            bytes.drain(..3);
        }
        let (text, is_exact): (String, bool) = match String::from_utf8(bytes) {
            Ok(text) => (text, true),
            Err(why) => (String::from_utf8_lossy(why.as_bytes()).into_owned(), false),
        };
        Some(TextFile { text, encoding, is_exact })
    }
}

/// Writes `text` into the file at `path` as `encoding` says.
///
/// It goes into a file beside the one at `path`, which then takes its place,
/// so a run that ends in the middle leaves what was there. Where the OS does
/// not let one take the other's place (another program has the file open), it
/// is written over.
///
/// A file that says it is for reading only is left as it is. On Windows the
/// new one keeps the old one's attributes and who may open it, elsewhere
/// what it may do (a script can still be run). A link stays a link: the file
/// it leads to is written.
///
/// Returns the stamp of what was written, or why it could not be, in the
/// OS's words.
pub fn write_text(path: &Path, text: &str, encoding: Encoding) -> Result<Stamp, String> {
    let bytes: Vec<u8> = encoding.bytes_of(text);
    let path: PathBuf = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let old: Option<std::fs::Metadata> = std::fs::metadata(&path).ok();
    if old.as_ref().is_some_and(|old| old.permissions().readonly()) {
        return Err("The file is read-only".to_string());
    }
    let beside: PathBuf = beside(&path);
    let in_its_place = || -> std::io::Result<Stamp> {
        std::fs::write(&beside, &bytes)?;
        if !cfg!(windows) && let Some(old) = &old {
            std::fs::set_permissions(&beside, old.permissions())?;
        }
        // Before it moves: what another program writes after is not ours.
        let stamp: Option<Stamp> = Stamp::of(&beside);
        put_in_place(&beside, &path, old.is_some())?;
        turbodot::flush_soon(&path);
        stamp.ok_or_else(|| std::io::ErrorKind::NotFound.into())
    };
    in_its_place()
        .or_else(|_| {
            let _ = std::fs::remove_file(&beside);
            std::fs::write(&path, &bytes)?;
            Stamp::of(&path).ok_or_else(|| std::io::ErrorKind::NotFound.into())
        })
        .map_err(|why: std::io::Error| in_words(&why))
}

/// The file beside the one at `path` that its next text is written into:
/// `.notes.md.1234.tmp`. The dot and the ending keep it out of other
/// programs' lists while it is there (Unity imports neither).
fn beside(path: &Path) -> PathBuf {
    let name: String = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}.{}.tmp", std::process::id()))
}

/// `why` as the OS says it, with no number after it: "Access is denied".
pub fn in_words(why: &std::io::Error) -> String {
    let words: String = why.to_string();
    let words: &str = words.split(" (os error").next().unwrap_or(&words);
    words.trim_end_matches('.').to_string()
}

/// Puts the file at `new` in the place of the one at `path`, which takes its
/// name; `is_there`: whether there is one.
#[cfg(windows)]
fn put_in_place(new: &Path, path: &Path, is_there: bool) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    if !is_there {
        return std::fs::rename(new, path);
    }
    let wide = |path: &Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let (path, new): (Vec<u16>, Vec<u16>) = (wide(path), wide(new));
    // SAFETY: both names end in a 0 and live until the call returns; the
    // other pointers may be null.
    let is_done: bool = unsafe { ReplaceFileW(path.as_ptr(), new.as_ptr(), std::ptr::null(), 0, std::ptr::null(), std::ptr::null()) } != 0;
    if is_done { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

#[cfg(not(windows))]
fn put_in_place(new: &Path, path: &Path, _is_there: bool) -> std::io::Result<()> {
    std::fs::rename(new, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> Option<(String, Encoding, bool)> {
        TextFile::of(bytes.to_vec()).map(|file| (file.text, file.encoding, file.is_exact))
    }

    /// A folder of this test's own in the system's temporary folder.
    fn test_folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_text_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn text_is_told_by_what_a_file_holds() {
        assert_eq!(read(b"a\tb\r\n"), Some(("a\tb\r\n".to_string(), Encoding::Utf8, true)));
        assert_eq!(read(&[0xEF, 0xBB, 0xBF, b'a']), Some(("a".to_string(), Encoding::Utf8WithMark, true)));
        assert_eq!(read(&[0xFF, 0xFE, b'a', 0, 0xE9, 0]), Some(("aé".to_string(), Encoding::Utf16LittleEnd, true)));
        assert_eq!(read(&[0xFE, 0xFF, 0, b'a']), Some(("a".to_string(), Encoding::Utf16BigEnd, true)));
        assert_eq!(read(b""), Some((String::new(), Encoding::Utf8, true)));
        assert_eq!(read(&[b'M', b'Z', 0, 1]), None);
    }

    /// Red when a text that a save would spoil says it can be typed in.
    #[test]
    fn letters_that_a_save_would_spoil_are_not_exact() {
        assert_eq!(read(&[b'a', 0xE9]), Some(("a\u{FFFD}".to_string(), Encoding::Utf8, false)), "an old code page");
        assert_eq!(read(&[0xFF, 0xFE, b'a', 0, 0x00, 0xD8]), Some(("a\u{FFFD}".to_string(), Encoding::Utf16LittleEnd, false)), "half a letter");
        assert_eq!(read(&[0xFF, 0xFE, b'a', 0, b'b']), Some(("a".to_string(), Encoding::Utf16LittleEnd, false)), "a byte too many");
    }

    /// Red when a save changes a file nobody typed in: its mark, its letters'
    /// bytes or its line ends.
    #[test]
    fn a_text_written_again_gives_the_same_bytes() {
        let folder: PathBuf = test_folder("again");
        let path: PathBuf = folder.join("notes.txt");
        for bytes in [&b"a\r\nb\nc"[..], &[0xEF, 0xBB, 0xBF, b'a'], &[0xFF, 0xFE, b'a', 0, 0x3D, 0xD8, 0x00, 0xDE], &[0xFE, 0xFF, 0, b'a'], b""] {
            std::fs::write(&path, bytes).unwrap();
            let file: TextFile = TextFile::of(bytes.to_vec()).unwrap();
            assert!(file.is_exact);
            let stamp: Stamp = write_text(&path, &file.text, file.encoding).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert_eq!(Stamp::of(&path), Some(stamp), "what was written is known by its stamp");
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1, "nothing is left beside it");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Red when a save goes over a file that is for reading only, says nothing
    /// of it, or takes from a file what it may do.
    #[test]
    fn a_file_keeps_what_it_may_do() {
        let folder: PathBuf = test_folder("may");
        let path: PathBuf = folder.join("run.sh");
        std::fs::write(&path, "old").unwrap();
        let mut may: std::fs::Permissions = std::fs::metadata(&path).unwrap().permissions();
        may.set_readonly(true);
        std::fs::set_permissions(&path, may.clone()).unwrap();
        assert_eq!(write_text(&path, "new", Encoding::Utf8), Err("The file is read-only".to_string()));
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        #[allow(clippy::permissions_set_readonly_false)]
        may.set_readonly(false);
        std::fs::set_permissions(&path, may).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o750)).unwrap();
            write_text(&path, "new", Encoding::Utf8).unwrap();
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o750);
        }
        write_text(&path, "newer", Encoding::Utf8).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"newer");
        let nowhere: PathBuf = folder.join("no folder").join("a.txt");
        assert!(write_text(&nowhere, "a", Encoding::Utf8).is_err_and(|why| !why.contains("os error")));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
