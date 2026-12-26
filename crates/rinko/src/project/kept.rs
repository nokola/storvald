//! Files that Rinko keeps from one start of a project to the next, in
//! `target/rinko/kept`. Everything in them can be made again: one that is
//! broken, or of another Rinko, counts as not there.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use rayon::prelude::*;
use rinko_player::encode::{Encoded, bytes_from_message, message_from_bytes};

use super::files;
use super::metadata::Options;
use super::scripts::newest_in;
use crate::cargo_settings;
use crate::player_source;
use crate::written::{self, number_of};

/// What was kept as `kind` for these options. Looked for without asking cargo,
/// which takes a second.
pub fn read<T: Encoded>(options: &Options, kind: &str) -> Option<T> {
    let mut bytes: Vec<u8> = target_dirs(&options.folder).into_iter().find_map(|folder| fs::read(file_in(&folder.join("rinko"), options, kind)).ok())?;
    let checked: u64 = u64::from_le_bytes(*bytes.last_chunk()?);
    bytes.truncate(bytes.len() - size_of::<u64>());
    (checked == number_of(bytes.as_slice())).then(|| message_from_bytes(bytes).ok()).flatten()
}

/// `rinko_folder`: `Metadata::rinko_folder`.
pub fn write(rinko_folder: &Path, options: &Options, kind: &str, what: &impl Encoded) -> io::Result<()> {
    let mut bytes: Vec<u8> = bytes_from_message(what);
    bytes.extend(number_of(bytes.as_slice()).to_le_bytes());
    let to: PathBuf = file_in(rinko_folder, options, kind);
    fs::create_dir_all(to.parent().unwrap_or(rinko_folder))?;
    // In one step: two sessions of one project may end at once.
    let new: PathBuf = to.with_extension(format!("{kind}-{}", std::process::id()));
    fs::write(&new, bytes)?;
    fs::rename(&new, &to)
}

/// Deletes what was kept as `kind` for these options.
pub fn forget(options: &Options, kind: &str) {
    for folder in target_dirs(&options.folder) {
        // Most of these folders are not there.
        _ = fs::remove_file(file_in(&folder.join("rinko"), options, kind));
    }
}

/// Whoever has this file locked is writing what it keeps.
const LOCK: &str = "lock";

/// The longest a start waits for that.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// Has a session of the same project that starts now wait (`wait_for_writer`)
/// until what this returns is dropped, or this process is gone.
///
/// `None`: the file can't be made or locked, and nobody waits.
pub fn hold(rinko_folder: &Path, options: &Options) -> Option<File> {
    let file: PathBuf = file_in(rinko_folder, options, LOCK);
    fs::create_dir_all(file.parent()?).ok()?;
    let lock: File = File::options().create(true).write(true).truncate(false).open(file).ok()?;
    lock.try_lock().ok()?;
    Some(lock)
}

/// Waits while another session of the project writes what it keeps.
///
/// Needed because a program is stopped and run again within a tenth of a second:
/// the new session looked before the old one had written, and read the whole
/// project, which takes from seconds to a minute.
pub fn wait_for_writer(options: &Options) {
    let Some(lock) = target_dirs(&options.folder).into_iter().find_map(|folder| File::open(file_in(&folder.join("rinko"), options, LOCK)).ok()) else { return };
    let start: Instant = Instant::now();
    while matches!(lock.try_lock_shared(), Err(fs::TryLockError::WouldBlock)) && start.elapsed() < LONGEST_WAIT {
        thread::sleep(Duration::from_millis(5));
    }
}

fn file_in(rinko_folder: &Path, options: &Options, kind: &str) -> PathBuf {
    rinko_folder.join("kept").join(format!("{:016x}.{kind}", asked(options)))
}

/// Files, each with a number for what was in it. `None`: it was not there.
pub type Seen = Vec<(String, Option<u64>)>;

pub fn see(files: impl IntoIterator<Item = PathBuf>) -> Seen {
    files.into_iter().map(|file| (text(&file), number_in(&file))).collect()
}

/// The first file that is not as it was.
pub fn changed(seen: &Seen) -> Option<&str> {
    seen.par_iter().find_first(|(file, number)| number_in(Path::new(file)) != *number).map(|(file, _)| file.as_str())
}

/// Files and folders, each with when it was written, or the newest thing in it:
/// in nanoseconds since 1970. `None`: it was not there.
pub type Times = Vec<(String, Option<u64>)>;

pub fn times_of(paths: impl IntoIterator<Item = PathBuf>) -> Times {
    paths.into_iter().map(|path| (text(&path), time_of(&path))).collect()
}

/// Whether nothing there was written since.
pub fn have_same_times(times: &Times) -> bool {
    times.par_iter().all(|(path, time)| time_of(Path::new(path)) == *time)
}

fn time_of(path: &Path) -> Option<u64> {
    newest_in(path).map(|time| written::nanoseconds(time) as u64)
}

/// A number for what is in a file now.
fn number_in(file: &Path) -> Option<u64> {
    number_and_text(file).0
}

/// And its text, where it is one.
pub fn number_and_text(file: &Path) -> (Option<u64>, Option<String>) {
    match files::read_text(file) {
        Some(text) => (Some(number_of(text.as_bytes())), Some(text)),
        None => (fs::read(file).ok().map(|bytes| number_of(bytes.as_slice())), None),
    }
}

pub fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// What this Rinko is made of (`build.rs`), how it was asked, and what cargo and
/// rustc go by that no file says.
///
/// Not the time of its program file: Storvald, which has Rinko in it, is built
/// anew many times a day.
pub fn maker_of(options: &Options) -> u64 {
    number_of(&(env!("RINKO_MADE_OF"), player_source::number(), asked(options), cargo_settings::environment()))
}

/// Not what becomes of changed crates: the program that ran with them shows at the
/// next start whatever that has.
fn asked(options: &Options) -> u64 {
    let Options { purpose, folder, program, packages, tests_all_live, features, cargo_args, changed: _, builds_in: _ } = options;
    number_of(&(purpose, std::path::absolute(folder).ok(), program, packages, tests_all_live, features, cargo_args))
}

/// Folders cargo can build this project in.
fn target_dirs(folder: &Path) -> Vec<PathBuf> {
    let from_environment = ["CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"].into_iter().filter_map(std::env::var_os).map(|path| folder.join(path));
    let from_settings = cargo_settings::files_for(folder).into_iter().filter_map(|file| {
        // From the folder that `.cargo` is in.
        Some(file.parent()?.parent()?.join(target_dir_in(&fs::read_to_string(&file).ok()?)?))
    });
    from_environment.chain(from_settings).chain(cargo_settings::folders_up(folder).into_iter().map(|folder| folder.join("target"))).collect()
}

/// `target-dir` of `[build]` in a file of cargo's settings.
fn target_dir_in(settings: &str) -> Option<String> {
    let mut table: &str = "";
    for line in settings.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[') {
            table = name.trim_end_matches(']').trim();
        } else if let Some((name, value)) = line.split_once('=')
            && matches!((table, name.trim()), ("build", "target-dir") | ("", "build.target-dir"))
        {
            let value: &str = value.trim();
            let quote: char = value.chars().next().filter(|quote| matches!(quote, '"' | '\''))?;
            let path: &str = value[1..].split(quote).next()?;
            return Some(if quote == '"' { path.replace("\\\\", "\\") } else { path.to_string() });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_until_a_bit_is_wrong() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-kept-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let options = Options { folder: folder.clone(), ..Options::default() };
        let rinko_folder: PathBuf = target_dirs(&folder)[0].join("rinko");
        assert_eq!(read::<String>(&options, "test"), None);
        write(&rinko_folder, &options, "test", &"a text".to_string()).unwrap();
        assert_eq!(read::<String>(&options, "test").as_deref(), Some("a text"));
        assert_eq!(read::<String>(&Options { features: vec!["more".into()], ..options.clone() }, "test"), None);

        let file: PathBuf = file_in(&rinko_folder, &options, "test");
        let mut bytes: Vec<u8> = fs::read(&file).unwrap();
        let last: usize = bytes.len() - 1;
        bytes[last] ^= 1;
        fs::write(&file, bytes).unwrap();
        assert_eq!(read::<String>(&options, "test"), None);
        fs::remove_file(&file).unwrap();
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Red when a session starts with what was kept before the other one wrote, and
    /// when one that is killed while it writes is waited for.
    #[test]
    fn a_start_waits_for_a_session_that_writes() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-held-{}", std::process::id()));
        let options = Options { folder: folder.clone(), ..Options::default() };
        let rinko_folder: PathBuf = target_dirs(&folder)[0].join("rinko");
        wait_for_writer(&options);
        let held: File = hold(&rinko_folder, &options).unwrap();
        let writer = thread::spawn({
            let (rinko_folder, options) = (rinko_folder.clone(), options.clone());
            move || {
                thread::sleep(Duration::from_millis(100));
                write(&rinko_folder, &options, "test", &"new".to_string()).unwrap();
                drop(held);
            }
        });
        wait_for_writer(&options);
        assert_eq!(read::<String>(&options, "test").as_deref(), Some("new"));
        writer.join().unwrap();
        for kind in ["test", LOCK] {
            fs::remove_file(file_in(&rinko_folder, &options, kind)).unwrap();
        }
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_file_counts_as_changed_when_what_is_in_it_did() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-seen-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (code, picture, missing): (PathBuf, PathBuf, PathBuf) = (folder.join("a.rs"), folder.join("a.png"), folder.join("no"));
        fs::write(&code, "fn main() {}\r\n").unwrap();
        fs::write(&picture, [0xff, 0]).unwrap();
        let seen: Seen = see([code.clone(), picture.clone(), missing.clone()]);
        fs::write(&code, "fn main() {}\n").unwrap();
        assert_eq!(changed(&seen), None, "a line's end is no change");
        fs::write(&picture, [0xff, 1]).unwrap();
        assert_eq!(changed(&seen), Some(text(&picture).as_str()));
        fs::write(&picture, [0xff, 0]).unwrap();
        fs::write(&missing, "").unwrap();
        assert_eq!(changed(&seen), Some(text(&missing).as_str()));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_target_folder_is_read_from_cargos_settings() {
        assert_eq!(target_dir_in("[net]\nretry = 2\n[build]\njobs = 4\ntarget-dir = \"D:\\\\built\" # all of them\n").as_deref(), Some("D:\\built"));
        assert_eq!(target_dir_in("build.target-dir = '../built'\n").as_deref(), Some("../built"));
        assert_eq!(target_dir_in("[doc]\ntarget-dir = \"no\"\n"), None);
    }
}
