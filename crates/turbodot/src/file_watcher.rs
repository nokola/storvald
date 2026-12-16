//! Watches the folders the pages asked for (`FilesAsk`) through the OS,
//! with the `notify` crate (cargo feature `file_watch`).
//!
//! Needed on threads of its own, two of them. One starts and ends the
//! watches: Linux looks into every folder under a watched one, and a
//! network drive that is gone answers after many seconds. The other waits
//! for changes: the OS says a saved file in several pieces (emptied,
//! written, its time changed), and a build writes thousands of files. It
//! waits until the writing rests, then hands the loop one list with each
//! path once.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::files::FilesAsk;

/// How long nothing more must change before the changes are handed over.
const REST: Duration = Duration::from_millis(50);

/// The longest the first change of a list waits, while more keep coming.
const LONGEST_WAIT: Duration = Duration::from_millis(250);

/// What the thread calls each time there are changes to take. `None`
/// until the loop runs.
type Wake = Arc<Mutex<Option<Box<dyn Fn() + Send>>>>;

/// Each watched folder: as the page named it, and as the OS may.
///
/// Needed because macOS names a file by its folder's real place
/// (`/private/var` for `/var`), and a page compares with its own name for
/// it.
type Folders = Arc<Mutex<Vec<(PathBuf, PathBuf)>>>;

/// The loop's end of the threads that watch folders.
#[derive(Default)]
pub(crate) struct FileWatcher {
    /// `None` until the first ask: a program that watches nothing starts
    /// no threads.
    watch: Option<Watch>,
    /// Shared with the thread, and set later than it starts.
    ///
    /// Needed because a program's first page asks for its folder before
    /// the event loop runs, when there is nothing to wake yet.
    wake: Wake,
}

struct Watch {
    /// Asks on their way to the thread that starts and ends the watches.
    asks: Sender<FilesAsk>,
    folders: Folders,
    /// Lists of changed paths, one at a time.
    changed: Receiver<Vec<PathBuf>>,
}

impl FileWatcher {
    /// Has `wake` called, from the watching thread, each time there are
    /// changes to take.
    ///
    /// Needed because a PC's loop that waits draws no frame, and changes
    /// are taken at the start of one. Changes from before this call wait
    /// for the next `take_changed`.
    pub(crate) fn wake_with(&mut self, wake: impl Fn() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(wake));
    }

    /// Hands `ask` to the thread that carries it out, starting the threads
    /// at the first one.
    pub(crate) fn carry_out(&mut self, ask: FilesAsk) {
        log::info!("TURBODOT_FILES {ask:?}");
        if self.watch.is_none() {
            match Watch::start(self.wake.clone()) {
                Ok(watch) => self.watch = Some(watch),
                Err(why) => return log::warn!("TURBODOT_FILES no folder can be watched: {why}"),
            }
        }
        if let Some(watch) = &self.watch {
            // An error: the OS refused to watch at all, said in the log.
            let _ = watch.asks.send(ask);
        }
    }

    /// The paths that changed since the last call, each once.
    pub(crate) fn take_changed(&mut self) -> Vec<PathBuf> {
        let Some(watch) = &self.watch else { return Vec::new() };
        let mut out: Vec<PathBuf> = Vec::new();
        for paths in watch.changed.try_iter() {
            if paths.is_empty() {
                // Changes were lost: each folder stands for all it holds.
                out.extend(watch.folders.lock().unwrap_or_else(PoisonError::into_inner).iter().map(|(folder, _)| folder.clone()));
            }
            out.extend(paths.iter().map(|path| watch.as_the_page_names(path)));
        }
        out.sort();
        out.dedup();
        out
    }
}

impl Watch {
    fn start(wake: Wake) -> Result<Watch, String> {
        let (asks, to_carry_out): (Sender<FilesAsk>, Receiver<FilesAsk>) = mpsc::channel();
        let (to_loop, changed): (Sender<Vec<PathBuf>>, Receiver<Vec<PathBuf>>) = mpsc::channel();
        let folders: Folders = Folders::default();
        let of_thread: Folders = folders.clone();
        std::thread::Builder::new().name("turbodot-watches".to_string()).spawn(move || carry_out_asks(&to_carry_out, &of_thread, to_loop, wake)).map_err(|e| e.to_string())?;
        Ok(Watch { asks, folders, changed })
    }

    fn as_the_page_names(&self, path: &Path) -> PathBuf {
        let folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        if folders.iter().any(|(folder, _)| path.starts_with(folder)) {
            return path.to_path_buf();
        }
        folders.iter().find_map(|(folder, real)| path.strip_prefix(real).ok().map(|rest| folder.join(rest))).unwrap_or_else(|| path.to_path_buf())
    }
}

/// The thread that starts and ends the watches, until the loop is gone. It
/// owns the OS's watcher, and starts the thread that gathers what that
/// says.
///
/// A watch that has begun is said as a change of the folder itself:
/// what changed between the page's ask and that moment was not seen.
fn carry_out_asks(asks: &Receiver<FilesAsk>, folders: &Folders, to_loop: Sender<Vec<PathBuf>>, wake: Wake) {
    let (to_gather, events): (Sender<notify::Result<Event>>, Receiver<notify::Result<Event>>) = mpsc::channel();
    let mut watcher: RecommendedWatcher = match notify::recommended_watcher(to_gather) {
        Ok(watcher) => watcher,
        Err(why) => return log::warn!("TURBODOT_FILES no folder can be watched: {why}"),
    };
    if let Err(why) = std::thread::Builder::new().name("turbodot-files".to_string()).spawn({
        let (to_loop, wake): (Sender<Vec<PathBuf>>, Wake) = (to_loop.clone(), wake.clone());
        move || gather(&events, &to_loop, &wake)
    }) {
        return log::warn!("TURBODOT_FILES no folder can be watched: {why}");
    }
    while let Ok(ask) = asks.recv() {
        match ask {
            FilesAsk::Watch(folder) => {
                let real: PathBuf = folder.canonicalize().unwrap_or_else(|_| folder.clone());
                // Known before the first change in it can come.
                folders.lock().unwrap_or_else(PoisonError::into_inner).push((folder.clone(), real));
                if let Err(why) = watcher.watch(&folder, RecursiveMode::Recursive) {
                    log::warn!("TURBODOT_FILES `{}` is not watched: {why}", folder.display());
                    folders.lock().unwrap_or_else(PoisonError::into_inner).retain(|(of, _)| *of != folder);
                    continue;
                }
                if to_loop.send(vec![folder]).is_err() {
                    return;
                }
                call(&wake);
            }
            FilesAsk::StopWatching(folder) => {
                // An error: the folder was never watched, or is deleted.
                let _ = watcher.unwatch(&folder);
                folders.lock().unwrap_or_else(PoisonError::into_inner).retain(|(of, _)| *of != folder);
            }
        }
    }
}

/// Wakes the loop: there are changes to take.
fn call(wake: &Wake) {
    if let Some(wake) = &*wake.lock().unwrap_or_else(PoisonError::into_inner) {
        wake();
    }
}

/// The thread: gathers what the OS says until it rests, and hands it on
/// as one list, until the loop is gone. An empty list says that changes
/// were lost.
fn gather(events: &Receiver<notify::Result<Event>>, to_loop: &Sender<Vec<PathBuf>>, wake: &Wake) {
    while let Ok(first) = events.recv() {
        let started: Instant = Instant::now();
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut is_lost: bool = false;
        let mut take = |event: notify::Result<Event>| match event {
            // Read and opened: the file is as it was.
            Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
            Ok(event) if event.need_rescan() => is_lost = true,
            Ok(event) => paths.extend(event.paths),
            Err(why) => {
                log::warn!("TURBODOT_FILES changes were lost: {why}");
                is_lost = true;
            }
        };
        take(first);
        while started.elapsed() < LONGEST_WAIT {
            match events.recv_timeout(REST) {
                Ok(event) => take(event),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        paths.sort();
        paths.dedup();
        for list in [(!paths.is_empty()).then_some(paths), is_lost.then(Vec::new)].into_iter().flatten() {
            if to_loop.send(list).is_err() {
                return;
            }
            call(wake);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files written, renamed and deleted in a real folder, and in one
    /// under it, are said by the page's own name for the folder, each
    /// once, and the loop is woken. A folder watched no more is silent.
    #[test]
    fn a_folder_on_the_disk_says_what_changed_in_it() {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_file_watcher_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("docs")).expect("a folder of this test's own");
        std::fs::write(folder.join("docs/old.md"), "# Old").expect("a file in it");
        let (woken, wakes): (Sender<()>, Receiver<()>) = mpsc::channel();
        let mut watcher: FileWatcher = FileWatcher::default();
        assert_eq!(watcher.take_changed(), Vec::<PathBuf>::new(), "nothing is asked");
        // As a program's first page does: it asks, and the loop runs after.
        watcher.carry_out(FilesAsk::Watch(folder.clone()));
        watcher.wake_with(move || {
            let _ = woken.send(());
        });
        // Every path the watcher says until `wanted` are among them.
        let hear = |watcher: &mut FileWatcher, wanted: &[PathBuf]| -> Vec<PathBuf> {
            let mut heard: Vec<PathBuf> = Vec::new();
            while !wanted.iter().all(|path| heard.contains(path)) {
                wakes.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| panic!("wanted {wanted:?}, heard {heard:?}"));
                heard.extend(watcher.take_changed());
            }
            heard
        };
        hear(&mut watcher, std::slice::from_ref(&folder));
        let plan: PathBuf = folder.join("docs").join("plan.md");
        for text in ["", "# Plan", "# Plan\n- TODO"] {
            std::fs::write(&plan, text).expect("the file is written");
        }
        let heard: Vec<PathBuf> = hear(&mut watcher, std::slice::from_ref(&plan));
        assert!(heard.iter().all(|path| path.starts_with(&folder)), "{heard:?}");
        std::fs::rename(folder.join("docs").join("old.md"), folder.join("new.md")).expect("the file is renamed");
        hear(&mut watcher, &[folder.join("docs").join("old.md"), folder.join("new.md")]);
        std::fs::remove_file(&plan).expect("the file is deleted");
        hear(&mut watcher, std::slice::from_ref(&plan));

        watcher.carry_out(FilesAsk::StopWatching(folder.clone()));
        std::thread::sleep(REST * 4);
        watcher.take_changed();
        std::fs::write(folder.join("late.md"), "").expect("the file is written");
        std::thread::sleep(REST * 4);
        assert_eq!(watcher.take_changed(), Vec::<PathBuf>::new());
        // A folder that is not there stops nothing.
        watcher.carry_out(FilesAsk::Watch(folder.join("nowhere")));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
