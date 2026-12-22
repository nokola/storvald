//! Storvald takes a new version of itself (docs/todo-updates.md/UP3): a new
//! program waits beside the running one, takes its place at a press on
//! Update, and Storvald starts again as it was left.
//!
//! The new program waits as `storvald.new.exe` (`storvald.new` elsewhere),
//! checked that it starts (`storvald self-check`). A program that cannot
//! start never takes the place of one that can. The swap keeps the running
//! one as `storvald.old.exe`: Windows refuses to write over a program that
//! runs, and lets it be renamed. Then the window closes, writes how it was
//! left, and `main` starts the new program in the same place.
//!
//! Where a new program comes from: Storvald's own build (`own_build`).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use crate::own_build::{Built, CargoBuild};

/// The call (`storvald self-check`) with which a new program shows that it
/// starts.
pub const SELF_CHECK: &str = "self-check";

/// The call with which a program opens its window on a folder of data of
/// its own (`storvald --data-folder <folder>`).
pub const DATA_FOLDER: &str = "--data-folder";

/// How long a new program may take to say that it starts. Windows looks
/// through a program file it has not seen before at its first start, a few
/// seconds for one of Storvald's size.
const LONGEST_CHECK: Duration = Duration::from_secs(60);

/// What `storvald self-check` prints when the program starts.
pub fn starts_line() -> String {
    format!("storvald {} starts", env!("CARGO_PKG_VERSION"))
}

/// The file beside `program` with `part` before its extension:
/// `storvald.new.exe` for `new`.
pub fn beside(program: &Path, part: &str) -> PathBuf {
    let stem: String = program.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let name: String = match program.extension() {
        Some(extension) => format!("{stem}.{part}.{}", extension.to_string_lossy()),
        None => format!("{stem}.{part}"),
    };
    program.with_file_name(name)
}

/// What Storvald does to its own program file: builds it from its sources,
/// has a new one wait beside it, puts that one in its place.
///
/// Needed behind one trait so a test builds nothing, and replaces no file of
/// its own: it says what a build gave and sees what was asked.
pub trait OwnProgram: Send + Sync {
    /// Builds Storvald from the sources in `folder`.
    ///
    /// Returns the program and the files it was built from; or what the
    /// build said, when it failed. It ends early once `is_stopped` says so.
    ///
    /// WARNING: takes seconds to minutes: call it on a thread.
    fn build(&self, folder: &Path, is_stopped: &dyn Fn() -> bool) -> Result<Built, String>;

    /// The files the last build of the sources in `folder` was made from.
    /// `None`: they were never built, and their first build takes minutes,
    /// not seconds.
    fn sources(&self, folder: &Path) -> Option<Vec<PathBuf>>;

    /// When the running program was built: the time its file was written.
    fn built_at(&self) -> Option<SystemTime>;

    /// Has `program` wait beside the running one, checked that it starts.
    ///
    /// Returns why it does not wait there.
    ///
    /// WARNING: waits for the program's check, seconds at its first start:
    /// call it on a thread.
    fn prepare(&self, program: &Path) -> Result<(), String>;

    /// Puts the waiting program in the running one's place. The running one
    /// goes on, from the file it now has; the next start is the new one.
    ///
    /// Returns why it stays as it was.
    fn swap_in(&self) -> Result<(), String>;

    /// Whether the program an update replaced is kept beside this one
    /// (`storvald.old.exe`).
    fn has_version_before(&self) -> bool;

    /// Puts the program an update replaced back in the running one's place,
    /// and keeps the running one as the waiting one (`storvald.new.exe`). The
    /// next start is the version before.
    ///
    /// Returns why it stays as it was.
    fn go_back(&self) -> Result<(), String>;

    /// Starts `program` in a window of its own, on a copy of Storvald's data
    /// in `data`, which holds it until the next call. A program this call
    /// started before is ended first.
    ///
    /// Returns why it did not start.
    fn open_beside(&self, program: &Path, data: &Path) -> Result<(), String>;
}

/// The program that runs now, and the files beside it.
#[derive(Default)]
pub struct RunningProgram {
    /// The program `open_beside` started last, while it may still run.
    beside: Mutex<Option<Child>>,
}

impl OwnProgram for RunningProgram {
    fn build(&self, folder: &Path, is_stopped: &dyn Fn() -> bool) -> Result<Built, String> {
        CargoBuild::of(folder).run(is_stopped)
    }

    fn sources(&self, folder: &Path) -> Option<Vec<PathBuf>> {
        CargoBuild::of(folder).sources()
    }

    fn built_at(&self) -> Option<SystemTime> {
        std::env::current_exe().and_then(std::fs::metadata).and_then(|file| file.modified()).ok()
    }

    fn prepare(&self, program: &Path) -> Result<(), String> {
        let running: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
        let waiting: PathBuf = beside(&running, "new");
        std::fs::copy(program, &waiting).map_err(|e| format!("{}: {e}", waiting.display()))?;
        check_starts(&waiting)
    }

    fn swap_in(&self) -> Result<(), String> {
        let running: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
        replace(&running, &beside(&running, "new"), &beside(&running, "old"))
    }

    fn has_version_before(&self) -> bool {
        std::env::current_exe().is_ok_and(|running| beside(&running, "old").is_file())
    }

    fn go_back(&self) -> Result<(), String> {
        let running: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
        replace(&running, &beside(&running, "old"), &beside(&running, "new"))
    }

    fn open_beside(&self, program: &Path, data: &Path) -> Result<(), String> {
        let mut beside = self.beside.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(mut child) = beside.take() {
            // An error: it has ended already.
            let _ = child.kill();
            let _ = child.wait();
        }
        // Its keeper runs from the same file, and ends with its programs.
        crate::keeper_link::KeptPrograms::new(&data.join("data"), crate::keeper_link::KeeperStart::None).end_kept();
        let file_name = program.file_name().ok_or("the build names no program")?;
        let copy: PathBuf = data.join(file_name);
        let began: Instant = Instant::now();
        while let Err(why) = std::fs::copy(program, &copy) {
            // The keeper's process ends a moment after it was told.
            if began.elapsed() > Duration::from_secs(3) {
                return Err(format!("{}: {why}", copy.display()));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let child: Child = Command::new(&copy).arg(DATA_FOLDER).arg(data.join("data")).spawn().map_err(|e| format!("{}: {e}", copy.display()))?;
        *beside = Some(child);
        Ok(())
    }
}

/// Runs `program self-check` and waits for it, `LONGEST_CHECK` at most.
///
/// Returns why it does not start: what it said of itself, or that it said
/// nothing in time.
pub fn check_starts(program: &Path) -> Result<(), String> {
    let mut command: Command = Command::new(program);
    command.arg(SELF_CHECK).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::programs::without_window(&mut command);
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
    let said: String = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() && said.starts_with("storvald ") && said.ends_with(" starts") {
        return Ok(());
    }
    let trouble: String = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if trouble.is_empty() { format!("it ended with {}", output.status) } else { trouble })
}

/// Puts `new` in the place of `running`, and keeps `running` as `old`. What
/// was in `old` before is deleted first, or renamed aside
/// (`storvald.old.1.exe`) while it runs: the keeper of an earlier update may
/// (`keeper`).
///
/// Returns why it did not. `running` is then as it was.
pub fn replace(running: &Path, new: &Path, old: &Path) -> Result<(), String> {
    if !new.is_file() {
        return Err(format!("{} is not there", new.display()));
    }
    if old.exists() && std::fs::remove_file(old).is_err() {
        let aside: PathBuf = (1..100).map(|number| beside(running, &format!("old.{number}"))).find(|aside| !aside.exists()).ok_or_else(|| format!("{} is in use", old.display()))?;
        std::fs::rename(old, &aside).map_err(|e| format!("{}: {e}", old.display()))?;
    }
    replace_with_backup(running, new, old)
}

/// Deletes the programs an update renamed aside while they ran
/// (`storvald.old.1.exe`); those that still run stay. The one before this
/// version (`storvald.old.exe`) stays until the next update.
///
/// WARNING: looks through the program's folder: call it on a thread.
pub fn delete_old_programs() {
    let Ok(running) = std::env::current_exe() else { return };
    for number in 1..100 {
        let aside: PathBuf = beside(&running, &format!("old.{number}"));
        if aside.exists() {
            // An error: it still runs, and goes at a later start.
            let _ = std::fs::remove_file(&aside);
        }
    }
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

/// Set once a press on Update put a new program in place.
static IS_RESTART_ASKED: AtomicBool = AtomicBool::new(false);

/// Has `main` start the program again once its window has closed.
pub fn restart_when_closed() {
    IS_RESTART_ASKED.store(true, Ordering::Release);
}

/// Whether a press on Update asked for a start once the window has closed.
pub fn is_restart_asked() -> bool {
    IS_RESTART_ASKED.load(Ordering::Acquire)
}

/// Starts the program's file again with `args`, the words this run was
/// started with.
///
/// Called once the window has closed: how it was left is written by then,
/// so the new program opens as the old one was.
///
/// Returns why it did not start.
pub fn start_again(args: &[String]) -> Result<(), String> {
    let program: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(&program).args(args).spawn().map(drop).map_err(|e| format!("{}: {e}", program.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this test's own in the system's temporary folder.
    fn test_folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_update_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a test folder can be made");
        folder
    }

    #[test]
    fn the_waiting_program_has_its_part_before_the_extension() {
        assert_eq!(beside(Path::new("C:/p/storvald.exe"), "new"), PathBuf::from("C:/p/storvald.new.exe"));
        assert_eq!(beside(Path::new("/usr/bin/storvald"), "old"), PathBuf::from("/usr/bin/storvald.old"));
    }

    /// Red when a program that runs cannot be swapped: on Windows its file is
    /// in use. A program of the OS's own stands in for Storvald, and waits.
    #[test]
    fn a_program_that_runs_is_swapped_and_runs_on() {
        let folder: PathBuf = test_folder("swap");
        let (waits, args): (PathBuf, Vec<&str>) = if cfg!(windows) { (PathBuf::from(std::env::var_os("SystemRoot").expect("Windows names its folder")).join("System32").join("PING.EXE"), vec!["-n", "4", "127.0.0.1"]) } else { (PathBuf::from("/bin/sleep"), vec!["3"]) };
        let running: PathBuf = folder.join(if cfg!(windows) { "storvald.exe" } else { "storvald" });
        std::fs::copy(&waits, &running).expect("a program to run");
        let mut child: Child = Command::new(&running).args(&args).stdout(Stdio::null()).spawn().expect("it starts");
        let (new, old): (PathBuf, PathBuf) = (beside(&running, "new"), beside(&running, "old"));
        std::fs::write(&new, b"the new one").expect("a new program");
        let built_at: SystemTime = SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&new).and_then(|file| file.set_modified(built_at)).expect("its time can be set");
        std::fs::write(&old, b"the one before").expect("an old program");
        if cfg!(windows) {
            assert!(std::fs::write(&running, b"over it").is_err(), "Windows refuses to write over a program that runs");
        }
        replace(&running, &new, &old).expect("it is swapped while it runs");
        assert_eq!(std::fs::read(&running).expect("the new one is in its place"), b"the new one");
        assert_eq!(std::fs::metadata(&running).and_then(|file| file.modified()).expect("it has a time"), built_at, "the time it was built, which the next build's changes are counted from");
        assert!(!new.exists());
        assert_eq!(std::fs::metadata(&old).expect("the running one is kept").len(), std::fs::metadata(&waits).expect("the OS's program").len());
        assert!(child.try_wait().expect("it can be asked").is_none(), "it runs on");
        // A second update while it still runs: Windows deletes no program
        // that runs, and it goes aside.
        std::fs::write(&new, b"the newest").expect("a newer program");
        replace(&running, &new, &old).expect("a second update while the first one runs");
        assert_eq!(std::fs::read(&running).expect("the newest is in its place"), b"the newest");
        assert_eq!(std::fs::read(&old).expect("the one before is kept"), b"the new one");
        assert_eq!(beside(&running, "old.1").exists(), cfg!(windows));
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn with_no_new_program_nothing_changes() {
        let folder: PathBuf = test_folder("none");
        let running: PathBuf = folder.join("storvald.exe");
        std::fs::write(&running, b"the one that runs").expect("a program");
        let why: String = replace(&running, &beside(&running, "new"), &beside(&running, "old")).expect_err("there is nothing to swap in");
        assert!(why.contains("storvald.new.exe"), "{why}");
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
