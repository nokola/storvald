//! Whether files are still as they were when something was made of them.
//!
//! A note beside what was made says so: what it was made of, as one number,
//! and the time each file was written.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Writes the note.
///
/// `started`: when the making began. A file written after that may have been
/// read before, so the note never holds for it.
pub fn note(note: &Path, made_of: u64, files: &[PathBuf], started: SystemTime) -> io::Result<()> {
    let started: u128 = nanoseconds(started);
    let mut text: String = format!("{made_of:016x}\n");
    for file in files {
        let time: Option<u128> = time_of(file).filter(|time| *time < started);
        text += &format!("{} {}\n", time.unwrap_or(0), file.display());
    }
    fs::write(note, text)
}

/// Whether the note is there, was written for the same, and no file of it
/// changed.
pub fn still_holds(note: &Path, made_of: u64) -> bool {
    fs::read_to_string(note).is_ok_and(|text| text.lines().next() == Some(&format!("{made_of:016x}")) && have_same_times(&text))
}

/// Whether the note is there, whatever it was written for, and no file of it
/// changed.
pub fn files_hold(note: &Path) -> bool {
    fs::read_to_string(note).is_ok_and(|text| have_same_times(&text))
}

/// Has the note hold for nothing any more. `changed_in` finds what it did before.
pub fn let_lapse(note: &Path) -> io::Result<()> {
    let Ok(text) = fs::read_to_string(note) else { return Ok(()) };
    let files: &str = text.split_once('\n').map_or("", |(_, files)| files);
    fs::write(note, format!("over\n{files}"))
}

/// The files the note names that changed since. None when it is not there.
pub fn changed_in(note: &Path) -> Vec<PathBuf> {
    changed(&fs::read_to_string(note).unwrap_or_default()).map(PathBuf::from).collect()
}

/// The files the note names. None when it is not there.
pub fn files_in(note: &Path) -> Vec<PathBuf> {
    let text: String = fs::read_to_string(note).unwrap_or_default();
    text.lines().skip(1).filter_map(|line| Some(line.split_once(' ')?.1.into())).collect()
}

/// `text`: a note.
fn have_same_times(text: &str) -> bool {
    changed(text).next().is_none()
}

/// The files that changed since this note was written. `text`: a note.
fn changed(text: &str) -> impl Iterator<Item = &str> {
    let files = text.lines().skip(1).filter_map(|line| line.split_once(' '));
    files.filter(|(time, file)| time_of(Path::new(file)).is_none_or(|now| now.to_string() != *time)).map(|(_, file)| file)
}

/// What something is, as one number: another one for each. The same in every
/// run of this Rinko.
pub fn number_of(it: &(impl Hash + ?Sized)) -> u64 {
    let mut number: DefaultHasher = DefaultHasher::new();
    it.hash(&mut number);
    number.finish()
}

/// Which version of a file this is, told without reading it: how long it is,
/// and when it was written, in nanoseconds since 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stamp {
    pub bytes: u64,
    pub nanoseconds: u64,
}

rinko_player::encoded_structs! {
    Stamp { bytes, nanoseconds }
}

impl Stamp {
    /// `None`: there is no such file.
    pub fn of(file: &Path) -> Option<Stamp> {
        let about = fs::metadata(file).ok()?;
        Some(Stamp { bytes: about.len(), nanoseconds: nanoseconds(about.modified().ok()?) as u64 })
    }
}

fn time_of(file: &Path) -> Option<u128> {
    fs::metadata(file).and_then(|about| about.modified()).ok().map(nanoseconds)
}

/// Since 1970.
pub fn nanoseconds(time: SystemTime) -> u128 {
    time.duration_since(UNIX_EPOCH).map_or(0, |time| time.as_nanos())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_note_holds_until_a_file_changes() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-written-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (note_file, file): (PathBuf, PathBuf) = (folder.join("note.txt"), folder.join("a file.rs"));
        fs::write(&file, "1").unwrap();
        let later: SystemTime = SystemTime::now() + Duration::from_secs(1);
        let files: Vec<PathBuf> = vec![file.clone()];
        assert!(!still_holds(&note_file, 7));
        note(&note_file, 7, &files, later).unwrap();
        assert!(still_holds(&note_file, 7));
        assert!(!still_holds(&note_file, 8));

        fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
        assert!(!still_holds(&note_file, 7), "the file changed");
        assert_eq!(changed_in(&note_file), files);
        let_lapse(&note_file).unwrap();
        assert_eq!((files_in(&note_file), changed_in(&note_file)), (files.clone(), files.clone()));
        note(&note_file, 7, &files, later).unwrap();
        assert!(!still_holds(&note_file, 7), "the file changed while it was read");
        note(&note_file, 7, &files, later + Duration::from_secs(1)).unwrap();
        assert!(still_holds(&note_file, 7));
        let_lapse(&note_file).unwrap();
        assert!(!still_holds(&note_file, 7) && changed_in(&note_file).is_empty());
        fs::remove_dir_all(&folder).unwrap();
    }
}
