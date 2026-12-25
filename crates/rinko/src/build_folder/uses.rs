//! What in the build folder somebody still uses. The rest is deleted after a
//! month.
//!
//! Needed because cargo deletes nothing by itself: a new Rust, or a new version
//! of a crate, leaves the old one there for ever.
//!
//! Cargo puts a number of 16 digits into the name of each thing it builds:
//! `libserde-82250adf0dbdd46f.rlib`. A project has a note in `uses` with the
//! numbers of all that was built for it, and each start writes it anew. What is
//! in no note of the last 30 days goes. Whole players have a rule of their own
//! (`player_build::old_players`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rustc_hash::FxHashSet;

use super::BuildFolder;
use crate::player_build::{SHARED_PLAYERS, old_players};

const TIME_TO_KEEP: Duration = Duration::from_hours(30 * 24);

/// To look for what is old takes a second or two.
const TIME_BETWEEN_LOOKS: Duration = Duration::from_hours(24);

const USES: &str = "uses";
/// What is deleted is moved here first, in one step each. Cargo must not find
/// half of something.
const TRASH: &str = "trash";
/// How many bytes the folder had at the last look.
const SIZE: &str = "size.txt";

impl BuildFolder<'_> {
    /// Notes what the project uses that Rinko knows by this folder. `said`:
    /// files with cargo's messages from its builds.
    pub fn note_uses(&self, of: &Path, said: &[PathBuf]) -> io::Result<()> {
        let texts: Vec<String> = said.iter().filter_map(|file| fs::read_to_string(file).ok()).collect();
        let mut numbers: Vec<&str> = texts.iter().flat_map(|text| numbers_in(text)).collect();
        numbers.sort_unstable();
        numbers.dedup();
        let folder: PathBuf = self.path.join(USES);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(super::name_of_folder(of)), numbers.join("\n"))
    }

    /// Deletes what nobody used for 30 days, once a day. Not while another Rinko
    /// builds in the folder. `now`: the time, but for tests.
    pub fn tidy(&self, now: SystemTime) -> io::Result<()> {
        if age(&self.path.join(SIZE), now).is_some_and(|age| age < TIME_BETWEEN_LOOKS) || !self.try_hold()? {
            return Ok(());
        }
        let trash: PathBuf = self.path.join(TRASH);
        let used: FxHashSet<String> = self.used(now);
        let all_old: Vec<PathBuf> = [self.unused(&self.path, &used, now), old_players(&self.path, now)].concat();
        for (number, old) in all_old.iter().enumerate() {
            fs::create_dir_all(&trash)?;
            // An error: a program in it runs. The next look finds it again.
            _ = fs::rename(old, trash.join(format!("{number}-{}", std::process::id())));
        }
        self.let_go();
        _ = fs::remove_dir_all(&trash);
        fs::write(self.path.join(SIZE), bytes_in(&self.path).to_string())
    }

    /// How large the folder was at the last look. `None`: nobody has looked.
    pub fn size_bytes(&self) -> Option<u64> {
        fs::read_to_string(self.path.join(SIZE)).ok()?.parse().ok()
    }

    /// The numbers in all notes that are not too old. Deletes the others.
    fn used(&self, now: SystemTime) -> FxHashSet<String> {
        let mut used: FxHashSet<String> = FxHashSet::default();
        for note in entries(&self.path.join(USES)) {
            match age(&note, now).is_some_and(|age| age > TIME_TO_KEEP) {
                true => _ = fs::remove_file(&note),
                false => used.extend(fs::read_to_string(&note).unwrap_or_default().lines().map(str::to_string)),
            }
        }
        used
    }

    /// Files and folders with a number that is not `used`. One that is new stays:
    /// a build that is not done has no note.
    fn unused(&self, within: &Path, used: &FxHashSet<String>, now: SystemTime) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = Vec::new();
        for path in entries(within) {
            let name: String = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let numbers: Vec<&str> = numbers_in(&name).collect();
            if !numbers.is_empty() {
                let is_used: bool = numbers.iter().any(|number| used.contains(*number));
                if !is_used && age(&path, now).is_some_and(|age| age > TIME_TO_KEEP) {
                    found.push(path);
                }
            } else if path.is_dir() && !(within == self.path && [USES, TRASH, SHARED_PLAYERS].contains(&name.as_str())) {
                found.extend(self.unused(&path, used, now));
            }
        }
        found
    }
}

/// Cargo's numbers in this text: 16 digits from 0 to f.
fn numbers_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(|one: char| !one.is_ascii_alphanumeric()).filter(|word| word.len() == 16 && word.bytes().all(|one| matches!(one, b'0'..=b'9' | b'a'..=b'f')))
}

fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}

/// How long ago it was written. `None`: it is not there, or from the future.
fn age(path: &Path, now: SystemTime) -> Option<Duration> {
    now.duration_since(fs::metadata(path).ok()?.modified().ok()?).ok()
}

fn bytes_in(folder: &Path) -> u64 {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.metadata().map_or(0, |about| if about.is_dir() { bytes_in(&entry.path()) } else { about.len() })).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_folder::BuildNews;

    const DAY: Duration = Duration::from_hours(24);
    const USED: &str = "82250adf0dbdd46f";
    const OLD: &str = "0123456789abcdef";
    const NEW: &str = "fedcba9876543210";

    #[test]
    fn what_no_project_used_for_a_month_is_deleted() {
        let path: PathBuf = std::env::temp_dir().join(format!("rinko-uses-{}", std::process::id()));
        // All that this test writes is 40 days old by then.
        let now: SystemTime = SystemTime::now() + 40 * DAY;
        let write = |file: &str, text: &str, days_old: Option<u32>| {
            let file: PathBuf = path.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, text).unwrap();
            if let Some(days) = days_old {
                fs::File::options().write(true).open(&file).unwrap().set_modified(now - days * DAY).unwrap();
            }
        };
        let units = [format!("x86/debug/build/serde/{USED}/out/libserde.rlib"), format!("x86/debug/build/serde/{OLD}/out/libserde.rlib"), format!("debug/deps/liblog-{OLD}.rlib"), format!("debug/deps/liblog-{NEW}.rlib"), "debug/.cargo-lock".to_string(), format!("{SHARED_PLAYERS}/{NEW}/made-of.txt"), format!("{SHARED_PLAYERS}/{OLD}/made-of.txt")];
        units.iter().for_each(|unit| write(unit, "12345", unit.contains(NEW).then_some(if unit.starts_with(SHARED_PLAYERS) { 6 } else { 1 })));
        write("said.jsonl", &format!("{{\"filenames\":[\"D:\\\\x86\\\\debug\\\\build\\\\serde\\\\{USED}\\\\out\\\\libserde.rlib\"]}}"), None);
        let nobody = |_: BuildNews<'_>| panic!("it does not wait");
        let folder = BuildFolder::at(path.clone(), &nobody);
        folder.note_uses(Path::new("app"), &[path.join("said.jsonl")]).unwrap();
        let note: PathBuf = entries(&path.join(USES)).next().unwrap();
        assert_eq!(fs::read_to_string(&note).unwrap(), USED);
        fs::File::options().write(true).open(&note).unwrap().set_modified(now - 29 * DAY).unwrap();
        write(&format!("{USES}/other"), OLD, Some(31));
        let left = || units.iter().map(|unit| path.join(unit).exists()).collect::<Vec<bool>>();

        let other = BuildFolder::at(path.clone(), &nobody);
        other.hold().unwrap();
        folder.tidy(now).unwrap();
        assert_eq!((left(), folder.size_bytes()), (vec![true; 7], None), "another builds in it");
        drop(other);
        // On Linux a process that another test starts just now has the lock too,
        // for a moment: it is a copy of this one until its own program runs.
        let tidy_until = |at: SystemTime, expected: [bool; 7]| {
            let is_done = |_: &u32| {
                std::thread::sleep(Duration::from_millis(20));
                folder.tidy(at).unwrap();
                left() == expected
            };
            assert!((0..200).any(|turn| is_done(&turn)), "{:?} for {expected:?}", left());
        };
        tidy_until(now, [true, false, false, true, true, true, false]);
        assert!(!path.join(TRASH).exists() && !path.join(USES).join("other").exists());
        assert!(folder.size_bytes().is_some_and(|size| size >= 15), "{:?}", folder.size_bytes());

        // The project is gone for a month.
        fs::File::options().write(true).open(path.join(SIZE)).unwrap().set_modified(now).unwrap();
        folder.tidy(now + DAY / 2).unwrap();
        assert!(left()[0], "looks once a day");
        tidy_until(now + 2 * DAY, [false, false, false, true, true, false, false]);
        fs::remove_dir_all(&path).unwrap();
    }
}
