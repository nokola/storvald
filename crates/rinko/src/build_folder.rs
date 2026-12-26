//! The folder cargo builds other people's crates in: one for all projects of
//! this computer, so that the second project has them at once.
//!
//! Everything in it can be made again: it may be deleted at any time.

mod uses;

use std::cell::RefCell;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::children;
use crate::tools::CargoNews;
use crate::written::number_of;

/// Names another place for it.
///
/// WARNING: a short one on Windows. Microsoft's linker and C compiler open no
/// file whose path is longer than 260 characters, and cargo's names in a build
/// folder take up to 150.
pub const MOVED_TO: &str = "RINKO_BUILD";

/// What a person who waits for a build is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildNews<'a> {
    /// Another Rinko builds in the folder: this one waits until that is done.
    Waits,
    Cargo(CargoNews<'a>),
}

/// Where Rinko's own tests build, those in `tests` too: in the folder cargo has
/// for tests (`CARGO_TARGET_TMPDIR`). It tells only the latter where that is.
#[cfg(test)]
pub fn of_tests() -> PathBuf {
    let program: PathBuf = std::env::current_exe().expect("a program has a file");
    let cargos: &Path = program.ancestors().find(|folder| folder.join(".rustc_info.json").is_file()).expect("cargo built the test");
    cargos.join("tmp/rinko-build")
}

/// The build folder in the hands of one Rinko.
pub struct BuildFolder<'a> {
    path: PathBuf,
    on_news: &'a dyn Fn(BuildNews<'_>),
    held: RefCell<Option<File>>,
}

impl<'a> BuildFolder<'a> {
    /// The one of this computer's user.
    pub fn of_user(on_news: &'a dyn Fn(BuildNews<'_>)) -> Result<BuildFolder<'a>, String> {
        let from = |name: &str| std::env::var_os(name).filter(|path| !path.is_empty()).map(PathBuf::from);
        let caches = || match std::env::consts::OS {
            "windows" => from("LOCALAPPDATA"),
            "macos" => Some(from("HOME")?.join("Library/Caches")),
            _ => from("XDG_CACHE_HOME").or_else(|| Some(from("HOME")?.join(".cache"))),
        };
        let is_writable = |folder: &PathBuf| fs::create_dir_all(folder).is_ok();
        let usual = || caches().map(|caches| caches.join("rinko/build")).filter(is_writable);
        let path: PathBuf = from(MOVED_TO).or_else(usual).unwrap_or_else(|| std::env::temp_dir().join("rinko/build"));
        let path: PathBuf = std::path::absolute(&path).map_err(|why| format!("{}: {why}", path.display()))?;
        Ok(BuildFolder::at(path, on_news))
    }

    pub fn at(path: PathBuf, on_news: &'a dyn Fn(BuildNews<'_>)) -> BuildFolder<'a> {
        BuildFolder { path, on_news, held: RefCell::default() }
    }

    /// Tells what a cargo that builds in the folder is at.
    pub fn tell(&self, news: CargoNews<'_>) {
        (self.on_news)(BuildNews::Cargo(news));
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Keeps every other Rinko from building in the folder until `self` is
    /// dropped.
    ///
    /// Needed although cargo has a lock of its own: that one ends with cargo.
    /// Rinko reads the crates after it, while another project's cargo could
    /// write them again, and cargo has one name for the finished program of
    /// every project.
    pub fn hold(&self) -> Result<(), String> {
        let wait = || -> io::Result<()> {
            if !self.try_hold()? {
                (self.on_news)(BuildNews::Waits);
                let waits: File = self.lock_of_waiting()?;
                if !children::others_go_first() {
                    waits.lock_shared()?;
                }
                let file: File = self.lock_file()?;
                file.lock()?;
                *self.held.borrow_mut() = Some(file);
            }
            Ok(())
        };
        wait().map_err(|why| format!("can't lock `{}`: {why}", self.path.display()))
    }

    /// Returns once another Rinko waits in `hold`, but not for one that lets others
    /// go first itself: a build that nobody waits for ends then.
    pub fn until_others_wait(&self) -> io::Result<()> {
        const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(200);
        let waits: File = self.lock_of_waiting()?;
        loop {
            match waits.try_lock() {
                Ok(()) => waits.unlock()?,
                Err(TryLockError::WouldBlock) => return Ok(()),
                Err(TryLockError::Error(why)) => return Err(why),
            }
            std::thread::sleep(TIME_BETWEEN_LOOKS);
        }
    }

    /// `hold`, but returns false where that has to wait.
    fn try_hold(&self) -> io::Result<bool> {
        let mut held = self.held.borrow_mut();
        if held.is_none() {
            let file: File = self.lock_file()?;
            match file.try_lock() {
                Ok(()) => *held = Some(file),
                Err(TryLockError::WouldBlock) => return Ok(false),
                Err(TryLockError::Error(why)) => return Err(why),
            }
        }
        Ok(true)
    }

    fn let_go(&self) {
        *self.held.borrow_mut() = None;
    }

    fn lock_file(&self) -> io::Result<File> {
        self.file("rinko.lock")
    }

    /// Those that wait for the folder have it locked.
    fn lock_of_waiting(&self) -> io::Result<File> {
        self.file("rinko-waits.lock")
    }

    fn file(&self, name: &str) -> io::Result<File> {
        fs::create_dir_all(&self.path)?;
        File::options().create(true).truncate(false).write(true).open(self.path.join(name))
    }
}

/// A folder as a file's name in the build folder: another one for each.
pub fn name_of_folder(folder: &Path) -> String {
    format!("{:016x}", number_of(folder))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn one_waits_for_the_other_and_says_so() {
        let path: PathBuf = std::env::temp_dir().join(format!("rinko-hold-{}", std::process::id()));
        let nobody = |_: BuildNews<'_>| panic!("nobody is in it");
        let first = BuildFolder::at(path.clone(), &nobody);
        first.hold().unwrap();
        first.hold().unwrap();
        let (waits, is_waiting) = mpsc::channel();
        let second = std::thread::spawn({
            let path: PathBuf = path.clone();
            move || BuildFolder::at(path, &|_| waits.send(()).unwrap()).hold().unwrap()
        });
        is_waiting.recv().unwrap();
        // Red when a build that nobody waits for goes on.
        first.until_others_wait().unwrap();
        assert!(!second.is_finished());
        drop(first);
        second.join().unwrap();
        fs::remove_dir_all(&path).unwrap();
    }
}
