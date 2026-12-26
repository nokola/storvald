//! Programs that run while their source is edited: the whole of Rinko, from a
//! file's text to what the running program prints.

#[path = "../project/mod.rs"]
mod project;

mod as_built;
mod before_main;
mod build_ahead;
mod copied;
mod crates;
mod edits;
mod ends;
mod files;
mod gone;
mod left_out;
mod libraries;
mod many;
mod memory;
mod once;
mod stands_still;
mod start;
mod starts_itself;
mod statics;
mod texts;
mod threads;
mod values;

use std::path::{Path, PathBuf};
use std::time::Duration;

use project::live::{Live, TIME_TO_CHANGE, TIME_TO_START, answer_of, number_in};
use project::window::{with_window, with_window_in};
use project::{folder_of, forget_players, linked_folder, manifest, new_package, options_of, package, target_of, write, write_all};
use rinko::project::MistakeKind;
use rinko::session::{Ask, News};
