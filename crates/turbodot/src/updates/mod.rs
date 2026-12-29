//! A program finds its new versions, downloads them while it runs, and starts
//! again as the new one (cargo feature `updates`; Windows, macOS, Linux).
//!
//! A release is a folder on the web (`Release`), on any web server. Once the
//! window shows, and every six hours after, a thread downloads the release's
//! newest numbers (`latest.version.txt`, some 30 bytes): those alone, while
//! nothing is newer. Else the list too (`latest.jsonl`), signed: one signed
//! with another key is thrown away. Then the program for this system, whose
//! size and SHA-256 the list says. It waits beside the running one, checked
//! that it starts, until the person presses Update: then the two change places,
//! and the program starts again.
//!
//! A program names its release in `StartOptions::updates_from`, and its pages
//! have `host.updates`. These are the parts of that (`UpdateCheck`,
//! `ProgramFile`), for a program that puts them together in its own way.

mod check;
mod download;
pub(crate) mod in_loop;
mod program_file;
mod release;
mod unzip;

pub use crate::new_version::{NewVersion, Release, UpdatesAsk};
pub use check::{ReleasePart, UpdateCheck};
pub(crate) use in_loop::LoopUpdates;
pub use program_file::{ProgramFile, RunningProgram, SELF_CHECK, delete_old_programs, is_restart_asked, restart_when_closed, starts_line};
pub(crate) use program_file::start_again;
#[cfg(windows)]
pub(crate) use program_file::{note_restart_for_update, was_restarted_for_update};
pub use release::{Published, PublishedChanges, PublishedFile, this_system};
