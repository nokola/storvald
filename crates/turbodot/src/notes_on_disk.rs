//! What a program on a PC leaves on the disk when something goes wrong: the
//! note of a crash (`crash.txt`) and what it warned of (`log.txt`), both in its
//! data folder. On Android the system's own log and report have them.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use log::{Level, LevelFilter, Log, Metadata, Record};

/// The name of the note a crash leaves (`crate::panic`).
pub(crate) const CRASH_FILE: &str = "crash.txt";

/// The name of the file with the run's warnings.
const LOG_FILE: &str = "log.txt";

/// A log is no longer than this: a warning in each frame fills no disk.
const MOST_LOG_BYTES: usize = 1024 * 1024;

/// The note that the last crash of the program left in `data_folder`: when, the
/// message, the place in the code and the way there. Once taken it is there no
/// more: it goes on as `crash.before.txt`.
///
/// Needed so a program can say at its next start that it ended by itself, and
/// send or show why.
///
/// Returns `None` when there is none: a program that only lost a thread and was
/// then closed did not crash.
pub fn take_crash_note(data_folder: &Path) -> Option<String> {
    let file: PathBuf = data_folder.join(CRASH_FILE);
    let note: String = std::fs::read_to_string(&file).ok()?;
    let _ = std::fs::rename(&file, data_folder.join("crash.before.txt"));
    Some(note)
}

/// Writes the warnings and errors of this run into `log.txt` in `data_folder`,
/// from the first one on; those of the run before go on as `log.before.txt`.
///
/// Nothing when the program set a logger of its own before.
pub(crate) fn log_to_folder(data_folder: &Path) {
    let to_file: LogFile = LogFile { folder: data_folder.to_path_buf(), open: Mutex::new(Open::NotYet) };
    // Leaked: the logger is there until the program ends.
    if log::set_logger(Box::leak(Box::new(to_file))).is_ok() {
        log::set_max_level(LevelFilter::Warn);
    }
}

/// See `write_no_more`.
static IS_OVER: AtomicBool = AtomicBool::new(false);

/// From now on this run writes neither its log nor the note of a crash: both are
/// the next run's, which may have started.
pub(crate) fn write_no_more() {
    IS_OVER.store(true, Ordering::Relaxed);
}

/// Whether this run may still write its log and the note of a crash.
pub(crate) fn may_write() -> bool {
    !IS_OVER.load(Ordering::Relaxed)
}

/// Now, as a person writes it.
pub(crate) fn now_in_words() -> String {
    jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S").to_string()
}

struct LogFile {
    folder: PathBuf,
    open: Mutex<Open>,
}

/// The file, made at the first line: most runs warn of nothing.
enum Open {
    NotYet,
    /// With how much more it takes.
    File(File, usize),
    /// It cannot be written, or is full.
    Closed,
}

impl LogFile {
    fn write(&self, line: &str) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*open, Open::NotYet) {
            let file: PathBuf = self.folder.join(LOG_FILE);
            let _ = std::fs::rename(&file, self.folder.join("log.before.txt"));
            *open = File::create(&file).map_or(Open::Closed, |file| Open::File(file, MOST_LOG_BYTES));
        }
        if let Open::File(file, room) = &mut *open {
            match room.checked_sub(line.len()) {
                Some(left) if file.write_all(line.as_bytes()).is_ok() => *room = left,
                _ => *open = Open::Closed,
            }
        }
    }
}

impl Log for LogFile {
    /// The GPU's crates warn of what a driver does each time it starts: their
    /// errors alone.
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        let is_of_gpu: bool = ["wgpu", "naga"].iter().any(|name| metadata.target().starts_with(name));
        metadata.level() <= if is_of_gpu { Level::Error } else { Level::Warn }
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) && may_write() {
            self.write(&format!("{} {} {}: {}\n", now_in_words(), record.level(), record.target(), record.args()));
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_notes_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Red when a run with nothing to say makes a file, when the run before is
    /// lost, or when the log grows past its end.
    #[test]
    fn warnings_go_into_a_file_of_the_run() {
        let folder: PathBuf = folder("log");
        std::fs::write(folder.join(LOG_FILE), "the run before").unwrap();
        let log: LogFile = LogFile { folder: folder.clone(), open: Mutex::new(Open::NotYet) };
        let say = |level: Level, target: &str, words: &str| log.log(&Record::builder().level(level).target(target).args(format_args!("{words}")).build());
        say(Level::Info, "game", "loaded");
        say(Level::Warn, "wgpu_hal::vulkan", "a layer is missing");
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
        assert_eq!(read(LOG_FILE), "the run before", "nothing to say");
        say(Level::Warn, "game", "no such level");
        say(Level::Error, "wgpu_hal::vulkan", "the device is gone");
        let lines: Vec<String> = read(LOG_FILE).lines().map(|line| line[20..].to_string()).collect();
        assert_eq!(lines, ["WARN game: no such level", "ERROR wgpu_hal::vulkan: the device is gone"]);
        assert_eq!(read("log.before.txt"), "the run before");
        for _ in 0..3 {
            say(Level::Warn, "game", &"x".repeat(MOST_LOG_BYTES / 2));
        }
        assert!(read(LOG_FILE).len() <= MOST_LOG_BYTES);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_crash_note_is_taken_once() {
        let folder: PathBuf = folder("crash");
        assert_eq!(take_crash_note(&folder), None);
        std::fs::write(folder.join(CRASH_FILE), "it fell").unwrap();
        assert_eq!(take_crash_note(&folder).as_deref(), Some("it fell"));
        assert_eq!((take_crash_note(&folder), std::fs::read_to_string(folder.join("crash.before.txt")).ok().as_deref()), (None, Some("it fell")));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
