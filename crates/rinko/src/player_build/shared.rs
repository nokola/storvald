//! Players that another project can take. Two that are made of the same differ in
//! nothing but their name.
//!
//! Needed because cargo looks at every crate and links the player twice before
//! the first start of a project, although the second one of a template has all
//! that the first one has.

use std::env::consts::EXE_EXTENSION;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};

use rinko_player::alone;
use serde_json::Value;

use super::{NOTE, PlayerBuilt, link_or_copy, put};
use crate::cargo_settings;
use crate::tools::messages;
use crate::written::{self, number_of};

/// In the build folder: each player has a folder in it with its number.
pub const FOLDER: &str = "players";

/// They take up to 70 MB each once the project they were built for is gone, or
/// has another. Until then both have one file.
const MOST: usize = 3;

/// Since a project was given this one, or took it.
const TIME_TO_KEEP: Duration = Duration::from_hours(7 * 24);

/// Those in the build folder that go. Only for who holds it: one that is being
/// written looks as if somebody had stopped halfway. `now`: the time, but for
/// tests.
pub fn old(build_folder: &Path, now: SystemTime) -> Vec<PathBuf> {
    let last_use = |folder: &Path| fs::metadata(folder.join(NOTE)).and_then(|note| note.modified()).unwrap_or(UNIX_EPOCH);
    let players = fs::read_dir(build_folder.join(FOLDER)).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut players: Vec<(SystemTime, PathBuf)> = players.map(|folder| (last_use(&folder), folder)).collect();
    players.sort_unstable_by(|one, other| other.cmp(one));
    let is_old = |last_use: SystemTime| now.duration_since(last_use).is_ok_and(|age| age > TIME_TO_KEEP);
    players.into_iter().enumerate().filter(|(at, (last_use, _))| *at >= MOST || is_old(*last_use)).map(|(_, (_, folder))| folder).collect()
}

pub struct Shared {
    number: u64,
    files: PlayerBuilt,
}

impl Shared {
    /// `made_of`: what the project's own player is made of, but for its name.
    /// Cargo's settings, which can differ from project to project, are added here.
    pub fn of(build_folder: &Path, made_of: u64, built: &PlayerBuilt) -> Shared {
        let number: u64 = number_of(&(made_of, cargo_settings::number_for(built.folder())));
        let folder: PathBuf = build_folder.join(FOLDER).join(format!("{number:016x}"));
        let program: PathBuf = folder.join("player").with_extension(EXE_EXTENSION);
        Shared { number, files: PlayerBuilt::in_folder(&folder, program, &built.rustc) }
    }

    /// Has the project get this player as its own. Returns the source files it is
    /// made of. `None`: there is none, or a file it was built of has changed.
    pub fn take(&self, to: &PlayerBuilt) -> io::Result<Option<Vec<PathBuf>>> {
        if !written::still_holds(&self.files.note, self.number) || !has_all(&self.files) {
            return Ok(None);
        }
        copy(&self.files, to)?;
        // For `old`. An error: it goes sooner.
        _ = fs::File::options().write(true).open(&self.files.note).and_then(|note| note.set_modified(SystemTime::now()));
        Ok(Some(written::files_in(&self.files.note)))
    }

    /// Has other projects find the project's own one, and deletes those that are
    /// `old`. `sources`, `started`: see `written::note`.
    pub fn give(&self, build_folder: &Path, from: &PlayerBuilt, sources: &[PathBuf], started: SystemTime) -> io::Result<()> {
        fs::create_dir_all(self.files.folder())?;
        // Half of a player must not be taken.
        _ = fs::remove_file(&self.files.note);
        copy(from, &self.files)?;
        written::note(&self.files.note, self.number, sources, started)?;
        // One that can't be deleted yet runs. The next look finds it again.
        old(build_folder, SystemTime::now()).iter().for_each(|folder| _ = fs::remove_dir_all(folder));
        Ok(())
    }
}

fn copy(from: &PlayerBuilt, to: &PlayerBuilt) -> io::Result<()> {
    put(&from.program, &to.program, link_or_copy)?;
    // Code for the program that was there.
    _ = fs::remove_file(alone::code_file(&to.program));
    // Not one file for both: the next build writes into them.
    fs::copy(&from.names, &to.names)?;
    fs::copy(&from.messages, &to.messages)?;
    Ok(())
}

/// Whether the player is there, and all that cargo said it built for it: the
/// project needs what the build scripts wrote, and the procedural macros.
fn has_all(player: &PlayerBuilt) -> bool {
    let Ok(said) = fs::read_to_string(&player.messages) else { return false };
    // `executable`: the program itself, where cargo had it.
    let mut of_crates = messages(&said).filter(|message| !message["executable"].is_string());
    let is_there = |file: &Value| file.as_str().is_none_or(|file| Path::new(file).exists());
    player.program.exists() && player.names.exists() && of_crates.all(|message| is_there(&message["filenames"][0]) && is_there(&message["out_dir"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_used_last_stay_for_a_week() {
        let path: PathBuf = std::env::temp_dir().join(format!("rinko-players-{}", std::process::id()));
        let now: SystemTime = SystemTime::now();
        // Without a note: the build ended halfway.
        for (name, days) in [("a", Some(8)), ("b", Some(6)), ("c", Some(1)), ("d", None)] {
            let folder: PathBuf = path.join(FOLDER).join(name);
            fs::create_dir_all(&folder).unwrap();
            if let Some(days) = days {
                fs::write(folder.join(NOTE), "").unwrap();
                fs::File::options().write(true).open(folder.join(NOTE)).unwrap().set_modified(now - days * Duration::from_hours(24)).unwrap();
            }
        }
        let old_ones = |now: SystemTime| old(&path, now).iter().map(|folder| folder.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(old_ones(now), ["a", "d"]);
        assert_eq!(old_ones(now + Duration::from_hours(48)), ["b", "a", "d"]);
        assert_eq!(old_ones(now - Duration::from_hours(48)), ["d"], "`c` is from the future, `a` is the third");
        fs::remove_dir_all(&path).unwrap();
    }
}
