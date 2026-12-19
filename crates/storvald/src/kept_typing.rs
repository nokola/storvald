//! What was typed into files and is not saved, kept in Storvald's own folder
//! until it is, as VS Code's "hot exit".
//!
//! Needed because Storvald may be ended by force, or the PC may stop: a file
//! is saved when the person leaves it, and until then its letters are nowhere
//! else. With it the window also closes over a file that cannot be saved, and
//! asks nothing: the next start has the typing again (`file_page::editing`).
//!
//! Each file has one of its own in `unsaved/`, written on a thread, with the
//! text the disk held when the typing began: what another program wrote
//! meanwhile comes in as it does while Storvald runs.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};

use serde::{Deserialize, Serialize};

use crate::UnsavedFile;
use crate::settings::write_whole;
use crate::text_file::{Encoding, TextFile, write_text};

/// The folder they are in, in Storvald's folder for app data.
const FOLDER: &str = "unsaved";

/// A file with typing that is not saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub project: PathBuf,
    /// Its path, as the project's page has it.
    pub path: String,
    pub encoding: Encoding,
    /// What the disk held when it was read or saved last.
    pub on_disk: String,
    pub typed: String,
}

impl Kept {
    fn file(&self) -> UnsavedFile {
        UnsavedFile { project: self.project.clone(), path: self.path.clone() }
    }

    /// Reads the one at `place`. `None`: there is none, or it is broken.
    pub fn read(place: &Path) -> Option<Kept> {
        serde_json::from_slice(&std::fs::read(place).ok()?).ok()
    }
}

/// What the thread that writes them is asked for.
enum Job {
    Write(PathBuf, Box<Kept>),
    Delete(PathBuf),
    /// Says whether all asked for before was done, then forgets what was not.
    Answer(Sender<bool>),
}

/// The files with typing that is kept, of every project.
#[derive(Debug, Default)]
pub struct KeptTyping {
    /// Where they are. `None`: kept nowhere, as in a test.
    folder: Option<PathBuf>,
    files: Vec<UnsavedFile>,
    /// The thread that writes them, from the first one on.
    writer: Option<Sender<Job>>,
}

/// A name for `file` that is the same in each run: its own, then 16 digits
/// that its project and its path make (FNV-1a).
fn name_of(file: &UnsavedFile) -> String {
    let project: std::borrow::Cow<'_, str> = file.project.to_string_lossy();
    let mark: u64 = project.bytes().chain([0]).chain(file.path.bytes()).fold(0xcbf2_9ce4_8422_2325, |mark, byte| (mark ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    let name: &str = file.path.rsplit(['/', '\\', ':']).next().unwrap_or_default();
    format!("{name}.{mark:016x}.json")
}

impl KeptTyping {
    /// Those of earlier runs, in `data_folder`.
    ///
    /// Gotcha: reads each of them at the start of the program. There is none,
    /// as a rule, and then one look at a folder is all it takes.
    pub fn read(data_folder: Option<&Path>) -> KeptTyping {
        let folder: Option<PathBuf> = data_folder.map(|data_folder| data_folder.join(FOLDER));
        let places = folder.as_ref().and_then(|folder| std::fs::read_dir(folder).ok()).into_iter().flatten().flatten().map(|entry| entry.path());
        let files: Vec<UnsavedFile> = places.filter(|place| place.extension().is_some_and(|ending| ending == "json")).filter_map(|place| Some(Kept::read(&place)?.file())).collect();
        KeptTyping { folder, files, writer: None }
    }

    /// Where the typing in `file` is kept; `None` when none is.
    pub fn place_of(&self, file: &UnsavedFile) -> Option<PathBuf> {
        Some(self.folder.as_ref().filter(|_| self.files.contains(file))?.join(name_of(file)))
    }

    /// The files with typing that is kept.
    pub fn files(&self) -> &[UnsavedFile] {
        &self.files
    }

    fn ask(&mut self, job: Job) {
        let writer: &Sender<Job> = self.writer.get_or_insert_with(|| {
            let (to_thread, asked) = mpsc::channel::<Job>();
            // An error: the OS has no thread to give. Nothing is kept then, and
            // `settle` says so.
            let _ = std::thread::Builder::new().name("storvald-unsaved".to_string()).spawn(move || {
                let mut is_all_done: bool = true;
                for job in asked {
                    match job {
                        Job::Write(place, kept) => is_all_done &= write_whole(&place, &kept).is_ok(),
                        // An error: it is gone.
                        Job::Delete(place) => {
                            let _ = std::fs::remove_file(place);
                        }
                        Job::Answer(to) => {
                            let _ = to.send(std::mem::replace(&mut is_all_done, true));
                        }
                    }
                }
            });
            to_thread
        });
        // An error: the thread is gone.
        let _ = writer.send(job);
    }

    /// Keeps `kept` in the place of what was kept of that file.
    pub fn keep(&mut self, kept: Kept) {
        let Some(folder) = &self.folder else { return };
        let file: UnsavedFile = kept.file();
        let place: PathBuf = folder.join(name_of(&file));
        if !self.files.contains(&file) {
            self.files.push(file);
        }
        self.ask(Job::Write(place, Box::new(kept)));
    }

    /// Nothing of `file` waits to be saved any more.
    pub fn forget(&mut self, file: &UnsavedFile) {
        if let Some(place) = self.place_of(file) {
            self.files.retain(|kept| kept != file);
            self.ask(Job::Delete(place));
        }
    }

    /// Waits until what was asked for is on the disk.
    ///
    /// Returns whether all of it is: false for a full disk, and where nothing
    /// is kept (`folder`).
    pub fn settle(&mut self) -> bool {
        if self.folder.is_none() {
            return false;
        }
        if self.writer.is_none() {
            return true;
        }
        let (to, answer) = mpsc::channel();
        self.ask(Job::Answer(to));
        answer.recv().unwrap_or(false)
    }

    /// Saves the typing kept of `file` into it, for a file that shows nowhere.
    ///
    /// Returns false, and changes nothing, when another program wrote it since,
    /// or it cannot be written: it is to be opened then, and says why.
    pub fn save(&mut self, file: &UnsavedFile) -> bool {
        let Some(kept) = self.place_of(file).and_then(|place| Kept::read(&place)) else { return false };
        let path: PathBuf = file.project.join(&file.path);
        let is_as_it_was: bool = std::fs::read(&path).ok().and_then(TextFile::of).is_some_and(|now| now.text == kept.on_disk && now.encoding == kept.encoding);
        let is_saved: bool = is_as_it_was && write_text(&path, &kept.typed, kept.encoding).is_ok();
        if is_saved {
            self.forget(file);
        }
        is_saved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this test's own in the system's temporary folder.
    fn test_folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_kept_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn kept(project: &Path, path: &str, typed: &str) -> Kept {
        Kept { project: project.to_path_buf(), path: path.to_string(), encoding: Encoding::Utf8, on_disk: "old\n".to_string(), typed: typed.to_string() }
    }

    /// The last typing of each file is there for the next run, and none of a
    /// file that was saved. Two files of one name are two.
    ///
    /// Red when a run finds an older text, another file's, or one it saved.
    #[test]
    fn the_next_run_finds_what_was_typed() {
        let data: PathBuf = test_folder("runs");
        let project: PathBuf = data.join("project");
        let mut first: KeptTyping = KeptTyping::read(Some(&data));
        assert!(first.files().is_empty() && first.settle());
        for (path, typed) in [("a/notes.md", "1"), ("b/notes.md", "2"), ("a/notes.md", "3\u{1F468}\n"), ("c.rs", "4")] {
            first.keep(kept(&project, path, typed));
        }
        let saved: UnsavedFile = UnsavedFile { project: project.clone(), path: "c.rs".to_string() };
        first.forget(&saved);
        assert!(first.settle());
        assert_eq!(std::fs::read_dir(data.join(FOLDER)).unwrap().count(), 2, "nothing is left of the one that was saved");
        std::fs::write(data.join(FOLDER).join("broken.json"), "{ \"project\"").unwrap();
        let second: KeptTyping = KeptTyping::read(Some(&data));
        assert_eq!(second.files().len(), 2);
        assert_eq!(second.place_of(&saved), None);
        let notes: UnsavedFile = UnsavedFile { project: project.clone(), path: "a/notes.md".to_string() };
        assert_eq!(second.place_of(&notes).and_then(|place| Kept::read(&place)), Some(kept(&project, "a/notes.md", "3\u{1F468}\n")));
        let _ = std::fs::remove_dir_all(&data);
    }

    /// Red when typing that has no page overwrites what another program wrote,
    /// or is forgotten without being saved.
    #[test]
    fn typing_is_saved_into_a_file_that_nobody_changed() {
        let data: PathBuf = test_folder("save");
        let project: PathBuf = data.join("project");
        std::fs::create_dir_all(&project).unwrap();
        let mut typing: KeptTyping = KeptTyping::read(Some(&data));
        for (path, now) in [("same.txt", "old\n"), ("other.txt", "theirs\n")] {
            std::fs::write(project.join(path), now).unwrap();
            typing.keep(kept(&project, path, "typed\n"));
        }
        assert!(typing.settle());
        let file = |path: &str| UnsavedFile { project: project.clone(), path: path.to_string() };
        assert_eq!([typing.save(&file("same.txt")), typing.save(&file("other.txt")), typing.save(&file("none.txt"))], [true, false, false]);
        assert_eq!(["same.txt", "other.txt"].map(|path| std::fs::read_to_string(project.join(path)).unwrap()), ["typed\n", "theirs\n"]);
        assert_eq!(typing.files(), [file("other.txt")]);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// With no folder to keep them in, the window asks before it closes.
    #[test]
    fn nothing_is_kept_without_a_folder() {
        let mut typing: KeptTyping = KeptTyping::read(None);
        typing.keep(kept(Path::new("p"), "a.txt", "typed"));
        assert!(typing.files().is_empty() && !typing.settle());
    }
}
