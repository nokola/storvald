//! Hears of the files that a person saves, and gathers those that belong
//! together.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use notify::event::{EventKind, ModifyKind};
use notify::{RecursiveMode, Watcher};

/// Several saves come together, and one save as several events.
const TIME_TO_GATHER: Duration = Duration::from_millis(10);

/// More files than a person saves at once: another branch, or a formatter. Its
/// changes make sense only together, so they get more time, until none came
/// for a while.
const MANY_FILES: usize = 5;
const TIME_BETWEEN_MANY: Duration = Duration::from_millis(100);
const TIME_FOR_MANY: Duration = Duration::from_secs(3);

/// Tells of every file that changes, in the folders it is told to watch.
pub struct Watch {
    watcher: notify::RecommendedWatcher,
    watched: Vec<(PathBuf, bool)>,
}

impl Watch {
    /// Calls `on_file` for each file that is written, made or deleted, on
    /// another thread, for as long as the result is held.
    pub fn new(on_file: impl Fn(PathBuf) + Send + 'static) -> Result<Watch, String> {
        let on_event = move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event
                && !event.kind.is_access()
            {
                // A file that changes in a folder changes the folder too, and
                // is told of itself.
                let is_content: bool = matches!(event.kind, EventKind::Modify(kind) if !matches!(kind, ModifyKind::Name(_)));
                event.paths.into_iter().filter(|path| !is_content || !path.is_dir()).for_each(&on_file);
            }
        };
        let watcher = notify::recommended_watcher(on_event).map_err(|why| why.to_string())?;
        Ok(Watch { watcher, watched: Vec::new() })
    }

    /// Watches these files and folders, and no others. With each, whether
    /// everything in it counts.
    pub fn follow(&mut self, wanted: Vec<(PathBuf, bool)>) {
        if wanted == self.watched {
            return;
        }
        for (path, _) in self.watched.iter().filter(|one| !wanted.contains(one)) {
            _ = self.watcher.unwatch(path);
        }
        for (path, is_whole) in wanted.iter().filter(|one| !self.watched.contains(one)) {
            // Not an error: a build script can name a file that is not there.
            _ = self.watcher.watch(path, if *is_whole { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive });
        }
        self.watched = wanted;
    }
}

/// What was edited at about the same time, to be taken in at once.
pub struct Gathered {
    files: Vec<PathBuf>,
    has_text: bool,
    since: Instant,
}

impl Gathered {
    pub fn new() -> Gathered {
        Gathered { files: Vec::new(), has_text: false, since: Instant::now() }
    }

    pub fn add_file(&mut self, file: PathBuf) {
        if !self.files.contains(&file) {
            self.files.push(file);
        }
    }

    /// An editor's text came, and is where it belongs already.
    pub fn note_text(&mut self) {
        self.has_text = true;
    }

    /// The files that were edited. `None`: there is nothing to take in. Without
    /// a file only texts were.
    pub fn take(&mut self) -> Option<Vec<PathBuf>> {
        let has_text: bool = std::mem::take(&mut self.has_text);
        (has_text || !self.files.is_empty()).then(|| std::mem::take(&mut self.files))
    }

    /// The next event that may belong to the same edit.
    pub fn next<T>(&self, waiting: &Receiver<T>) -> Option<T> {
        match self.files.len() {
            // A text comes alone, and shows at once.
            0 => waiting.try_recv().ok(),
            1..MANY_FILES => TIME_TO_GATHER.checked_sub(self.since.elapsed()).and_then(|left| waiting.recv_timeout(left).ok()),
            _ if self.since.elapsed() < TIME_FOR_MANY => waiting.recv_timeout(TIME_BETWEEN_MANY).ok(),
            _ => None,
        }
    }
}
