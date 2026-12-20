//! The terminals that were open as Storvald was closed, for the next start:
//! which there were (`OpenTerminal`, in `tabs.json`), and the last lines of
//! each in a file of its own, with their colors (`KeptText`).
//!
//! The program of one is gone with Storvald. A new one starts under the old
//! lines once a pane shows them: a shell, or `claude` on the same
//! conversation.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// The folder of the lines, in Storvald's folder for app data.
const FOLDER: &str = "terminals";

/// How many of a terminal's last lines are kept.
///
/// Read and shown in 2 ms, on a thread, with about 80 letters in each.
const LINES: usize = 1000;

/// A terminal that is open, or was as Storvald was closed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenTerminal {
    /// Its number among all of them. Its pane is known by it
    /// (`terminal::terminal_path`), also in the next run.
    pub id: u32,
    /// What its row says: its program's name.
    pub title: String,
    /// When it was opened (`22:14`).
    pub opened: String,
    /// The folder's name of the session it is for. `None`: a shell of the
    /// person's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

/// The file with the last lines of a terminal of an earlier run.
#[derive(Clone, Debug)]
pub struct KeptText(PathBuf);

impl KeptText {
    /// Of the terminal with the number `id`, in Storvald's folder
    /// `data_folder`.
    pub fn of(data_folder: &Path, id: u32) -> KeptText {
        KeptText(data_folder.join(FOLDER).join(format!("{id}.txt")))
    }

    /// Writes the last lines of `terminal`, when they changed since they were
    /// written last.
    ///
    /// An error is not told: nobody is there to read it as the window closes,
    /// and a terminal without its old lines is still one.
    pub fn keep(&self, terminal: &crate::terminal::Terminal) {
        if let Some(text) = terminal.lines_to_keep(LINES)
            && let Some(folder) = self.0.parent()
        {
            let _ = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&self.0, text));
        }
    }

    /// The lines, as a program writes them, with one after them that says when
    /// that was. `None` when there are none.
    pub fn read(self) -> Option<String> {
        let text: String = std::fs::read_to_string(&self.0).ok().filter(|text| !text.is_empty())?;
        let kept: Option<String> = std::fs::metadata(&self.0).and_then(|about| about.modified()).ok().and_then(day_and_time);
        let when: String = kept.map(|kept| format!(" from {kept}")).unwrap_or_default();
        Some(format!("{text}\r\n\x1b[0;2mI kept the lines above{when}. The shell below is new."))
    }
}

/// `at` as a person here writes it: `2026-12-19 23:40`.
fn day_and_time(at: SystemTime) -> Option<String> {
    let at: jiff::Timestamp = at.try_into().ok()?;
    Some(at.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string())
}

/// Deletes the lines of every terminal but those with a number in `open`.
pub fn forget_others(data_folder: &Path, open: &[u32]) {
    let files = std::fs::read_dir(data_folder.join(FOLDER)).into_iter().flatten().flatten().map(|entry| entry.path());
    let is_open = |file: &Path| file.file_stem().and_then(|name| name.to_str()?.parse().ok()).is_some_and(|id: u32| open.contains(&id));
    for file in files.filter(|file| !is_open(file)) {
        // An error: it is gone.
        let _ = std::fs::remove_file(file);
    }
}
