//! The program's own file, and the ones beside it: a new version waits as
//! `moon-lander.new.exe` (`moon-lander.new` elsewhere), checked that it starts,
//! and takes the running one's place.
//!
//! A program that cannot start never takes the place of one that can. Windows
//! neither writes over a program that runs nor deletes it, and lets it be
//! renamed: so the running one goes on as `moon-lander.old.exe`, the next start
//! is the new one, and that one deletes the old one (`delete_old_programs`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The call (`moon-lander self-check`) with which a new program shows that it
/// starts: it lays its first page out with no window, says so in one line
/// (`starts_line`), and ends.
pub const SELF_CHECK: &str = "self-check";

/// How long a new program may take to say that it starts. Windows looks
/// through a program file it has not seen before at its first start, a few
/// seconds for one of 40 MB.
const LONGEST_CHECK: Duration = Duration::from_secs(60);

/// What a program called `name` prints for `SELF_CHECK` when it starts.
pub fn starts_line(name: &str) -> String {
    format!("{name}{STARTS}")
}

/// What that line ends with.
const STARTS: &str = " starts";

/// The file beside `program` with `part` before its extension:
/// `moon-lander.new.exe` for `new`.
fn beside(program: &Path, part: &str) -> PathBuf {
    let stem: String = program.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let name: String = match program.extension() {
        Some(extension) => format!("{stem}.{part}.{}", extension.to_string_lossy()),
        None => format!("{stem}.{part}"),
    };
    program.with_file_name(name)
}

/// What an update does to the program's own file.
///
/// Needed behind a trait so a test replaces no file of its own: it sees what
/// was asked.
pub trait ProgramFile: Send + Sync {
    /// Has `program` wait beside the running one, checked that it starts.
    ///
    /// Returns why it does not wait there.
    ///
    /// WARNING: waits for the program's check, seconds at its first start:
    /// call it on a thread.
    fn prepare(&self, program: &Path) -> Result<(), String>;

    /// Puts the waiting program in the running one's place. The running one
    /// goes on, from the file it now has; the next start is the new one
    /// (`restart_when_closed`).
    ///
    /// Returns why it stays as it was.
    fn swap_in(&self) -> Result<(), String>;
}

/// The program that runs now, and the files beside it.
pub struct RunningProgram;

impl ProgramFile for RunningProgram {
    fn prepare(&self, program: &Path) -> Result<(), String> {
        let running: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
        let waiting: PathBuf = beside(&running, "new");
        std::fs::copy(program, &waiting).map_err(|e| format!("{}: {e}", waiting.display()))?;
        check_starts(&waiting)
    }

    fn swap_in(&self) -> Result<(), String> {
        let running: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
        replace(&running, &beside(&running, "new"))
    }
}

/// Runs `program self-check` and waits for it, `LONGEST_CHECK` at most.
///
/// Returns why it does not start: what it said of itself, or that it said
/// nothing in time.
fn check_starts(program: &Path) -> Result<(), String> {
    let mut command: Command = Command::new(program);
    command.arg(SELF_CHECK).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console flashes up.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child: Child = command.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let began: Instant = Instant::now();
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        if began.elapsed() > LONGEST_CHECK {
            let _ = child.kill();
            return Err(format!("it did not start within {} seconds", LONGEST_CHECK.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let output: std::process::Output = child.wait_with_output().map_err(|e| e.to_string())?;
    let said: String = String::from_utf8_lossy(&output.stdout).trim_end().to_string();
    if output.status.success() && said.ends_with(STARTS) {
        return Ok(());
    }
    let trouble: String = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if trouble.is_empty() { format!("it ended with {}", output.status) } else { trouble })
}

/// The names a program that an update replaced goes on under:
/// `moon-lander.old.exe`, then `moon-lander.old.1.exe` and on, for one that
/// still runs from an update before.
fn old_names(running: &Path) -> impl Iterator<Item = PathBuf> {
    std::iter::once(beside(running, "old")).chain((1..100).map(|number| beside(running, &format!("old.{number}"))))
}

/// Puts `new` in the place of `running`, which goes on under the first of
/// `old_names` that is free.
///
/// Returns why it did not. `running` is then as it was.
fn replace(running: &Path, new: &Path) -> Result<(), String> {
    if !new.is_file() {
        return Err(format!("{} is not there", new.display()));
    }
    // One that is there and does not run is deleted: it is free then.
    let old: PathBuf = old_names(running).find(|old| !old.exists() || std::fs::remove_file(old).is_ok()).ok_or_else(|| format!("{} is in use", beside(running, "old").display()))?;
    replace_with_backup(running, new, &old)
}

/// Deletes the programs that updates replaced, each once it has ended.
///
/// Needed because Windows deletes no program that runs, and the one before may
/// run on for hours: Storvald's goes on with the programs in its terminals.
///
/// WARNING: returns once none is left, which may be never: call it on a thread
/// of its own.
pub fn delete_old_programs() {
    let Ok(running) = std::env::current_exe() else { return };
    let mut wait: Duration = Duration::from_secs(1);
    while !delete_old(&running) {
        std::thread::sleep(wait);
        wait = (wait * 2).min(LONGEST_REST);
    }
}

/// The longest rest between two tries of `delete_old_programs`.
const LONGEST_REST: Duration = Duration::from_secs(60);

/// Deletes the programs beside `running` that updates replaced and that do not
/// run. Returns whether none is left.
fn delete_old(running: &Path) -> bool {
    // Each is tried: no `all`, which stops at the first that runs.
    old_names(running).filter(|old| old.exists() && std::fs::remove_file(old).is_err()).count() == 0
}

/// `ReplaceFileW`: one call that renames the running program and puts the
/// new one in its place.
#[cfg(windows)]
fn replace_with_backup(running: &Path, new: &Path, old: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    /// Windows' own number: the new file did not move, and the running one
    /// has the old one's name now.
    const ERROR_UNABLE_TO_MOVE_REPLACEMENT_2: i32 = 1177;
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain(Some(0)).collect() };
    let (running_w, new_w, old_w): (Vec<u16>, Vec<u16>, Vec<u16>) = (wide(running), wide(new), wide(old));
    // SAFETY: three paths that end in a zero, which live through the call;
    // no flags, and the two pointers Windows keeps for later are null.
    let is_done: bool = unsafe { ReplaceFileW(running_w.as_ptr(), new_w.as_ptr(), old_w.as_ptr(), 0, std::ptr::null(), std::ptr::null()) } != 0;
    if is_done {
        return Ok(());
    }
    let why: std::io::Error = std::io::Error::last_os_error();
    if why.raw_os_error() == Some(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2) {
        // An error: nothing more can be done, and it is said below.
        let _ = std::fs::rename(old, running);
    }
    Err(format!("{}: {why}", running.display()))
}

/// Two renames: a program that runs can be renamed on a Mac and on Linux.
#[cfg(not(windows))]
fn replace_with_backup(running: &Path, new: &Path, old: &Path) -> Result<(), String> {
    std::fs::rename(running, old).map_err(|e| format!("{}: {e}", running.display()))?;
    std::fs::rename(new, running).map_err(|e| {
        let _ = std::fs::rename(old, running);
        format!("{}: {e}", running.display())
    })
}

/// Set once a new program is in place.
static IS_RESTART_ASKED: AtomicBool = AtomicBool::new(false);

/// Has the program start again once its window has closed (`turbodot::start`).
pub fn restart_when_closed() {
    IS_RESTART_ASKED.store(true, Ordering::Release);
}

/// Whether the program starts again once its window has closed.
pub fn is_restart_asked() -> bool {
    IS_RESTART_ASKED.load(Ordering::Acquire)
}

/// Starts the program's file again with the words this run was started with.
///
/// Called once the window has closed: how it was left is written by then, so
/// the new program opens as the old one was.
///
/// Returns why it did not start.
pub(crate) fn start_again() -> Result<(), String> {
    let program: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
    let words: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut command: Command = Command::new(&program);
    command.args(words);
    #[cfg(windows)]
    command.env(RESTART_FOR_UPDATE, "1");
    command.spawn().map(drop).map_err(|e| format!("the new version did not start: {}: {e}", program.display()))
}

/// Environment variable `start_again` sets for the program it starts.
#[cfg(windows)]
const RESTART_FOR_UPDATE: &str = "TURBODOT_RESTART_FOR_UPDATE";

/// Set in a program that `start_again` started (`note_restart_for_update`).
#[cfg(windows)]
static WAS_RESTARTED_FOR_UPDATE: AtomicBool = AtomicBool::new(false);

/// Notes whether an update started this program in place of the one before,
/// and takes the mark out of the environment.
///
/// Needed on Windows so the new version puts its window in front
/// (`was_restarted_for_update`): the window of the version before has closed by
/// then, Windows lets only the program in front open a window in front, and
/// the new one opened behind another program's.
///
/// WARNING: call before the program starts another one, which would inherit
/// the mark and come to front too.
#[cfg(windows)]
pub(crate) fn note_restart_for_update() {
    if std::env::var_os(RESTART_FOR_UPDATE).is_some() {
        WAS_RESTARTED_FOR_UPDATE.store(true, Ordering::Release);
        // SAFETY: on Windows the environment is changed behind the system's
        // own lock, with other threads running too.
        unsafe { std::env::remove_var(RESTART_FOR_UPDATE) };
    }
}

/// True in a program that an update started in place of the one before
/// (`note_restart_for_update`).
#[cfg(windows)]
pub(crate) fn was_restarted_for_update() -> bool {
    WAS_RESTARTED_FOR_UPDATE.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    /// Red when a program that an update started does not know it, so its
    /// window opens behind, or leaves the mark for the programs it starts.
    #[cfg(windows)]
    #[test]
    fn a_program_restarted_for_an_update_knows_it_and_drops_the_mark() {
        note_restart_for_update();
        assert!(!was_restarted_for_update(), "started by a person");
        // SAFETY: on Windows the environment is changed behind the system's own lock.
        unsafe { std::env::set_var(RESTART_FOR_UPDATE, "1") };
        note_restart_for_update();
        assert!(was_restarted_for_update());
        assert!(std::env::var_os(RESTART_FOR_UPDATE).is_none(), "a program it starts is no such one");
    }

    /// A folder of this test's own in the system's temporary folder.
    fn test_folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_update_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a test folder can be made");
        folder
    }

    #[test]
    fn the_waiting_program_has_its_part_before_the_extension() {
        assert_eq!(beside(Path::new("C:/p/moon-lander.exe"), "new"), PathBuf::from("C:/p/moon-lander.new.exe"));
        assert_eq!(beside(Path::new("/usr/bin/moon-lander"), "old"), PathBuf::from("/usr/bin/moon-lander.old"));
    }

    /// Red when a program that runs cannot be swapped: on Windows its file is
    /// in use. A program of the OS's own stands in for the program, and waits.
    #[test]
    fn a_program_that_runs_is_swapped_and_runs_on() {
        let folder: PathBuf = test_folder("swap");
        let (waits, args): (PathBuf, Vec<&str>) = if cfg!(windows) { (PathBuf::from(std::env::var_os("SystemRoot").expect("Windows names its folder")).join("System32").join("PING.EXE"), vec!["-n", "4", "127.0.0.1"]) } else { (PathBuf::from("/bin/sleep"), vec!["3"]) };
        let running: PathBuf = folder.join(if cfg!(windows) { "moon-lander.exe" } else { "moon-lander" });
        std::fs::copy(&waits, &running).expect("a program to run");
        let mut child: Child = Command::new(&running).args(&args).stdout(Stdio::null()).spawn().expect("it starts");
        let [new, old, second_old]: [PathBuf; 3] = ["new", "old", "old.1"].map(|part| beside(&running, part));
        std::fs::write(&new, b"the new one").expect("a new program");
        let built_at: SystemTime = SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&new).and_then(|file| file.set_modified(built_at)).expect("its time can be set");
        std::fs::write(&old, b"one that has ended").expect("an old program");
        if cfg!(windows) {
            assert!(std::fs::write(&running, b"over it").is_err(), "Windows refuses to write over a program that runs");
        }
        replace(&running, &new).expect("it is swapped while it runs");
        assert_eq!(std::fs::read(&running).expect("the new one is in its place"), b"the new one");
        assert_eq!(std::fs::metadata(&running).and_then(|file| file.modified()).expect("it has a time"), built_at, "the time it was built, which the next build's changes are counted from");
        assert!(!new.exists());
        assert_eq!(std::fs::metadata(&old).expect("the running one has a file").len(), std::fs::metadata(&waits).expect("the OS's program").len());
        assert!(child.try_wait().expect("it can be asked").is_none(), "it runs on");
        // A second update while it still runs: Windows deletes no program
        // that runs, and the next one takes another name.
        std::fs::write(&new, b"the newest").expect("a newer program");
        replace(&running, &new).expect("a second update while the first one runs");
        assert_eq!(std::fs::read(&running).expect("the newest is in its place"), b"the newest");
        assert_eq!(second_old.exists(), cfg!(windows));
        // What does not run goes at once, the other once it has ended.
        assert_eq!((delete_old(&running), old.exists(), second_old.exists()), (!cfg!(windows), cfg!(windows), false));
        let _ = child.kill();
        let _ = child.wait();
        let ended: Instant = Instant::now();
        while !delete_old(&running) {
            assert!(ended.elapsed() < Duration::from_secs(20), "a program that has ended is deleted");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(std::fs::read_dir(&folder).expect("the folder").count(), 1, "the program alone is left");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn with_no_new_program_nothing_changes() {
        let folder: PathBuf = test_folder("none");
        let running: PathBuf = folder.join("moon-lander.exe");
        std::fs::write(&running, b"the one that runs").expect("a program");
        let why: String = replace(&running, &beside(&running, "new")).expect_err("there is nothing to swap in");
        assert!(why.contains("moon-lander.new.exe"), "{why}");
        assert_eq!(std::fs::read(&running).expect("it is there"), b"the one that runs");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Red when a program that does not say it starts is taken for one that
    /// does: a program of the OS's own says nothing of the kind.
    #[test]
    fn a_program_that_does_not_say_it_starts_is_refused() {
        let other: PathBuf = if cfg!(windows) { PathBuf::from(std::env::var_os("SystemRoot").expect("Windows names its folder")).join("System32").join("whoami.exe") } else { PathBuf::from("/bin/echo") };
        assert!(check_starts(&other).is_err());
        assert!(check_starts(Path::new("no such program")).is_err());
    }
}
