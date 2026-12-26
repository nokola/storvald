//! A project that runs live in a session of the test's own.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rinko::project::{Last, NewCrates, Options, Project};
use rinko::session::{self, Ask, News, Settings};

use super::{folder_of, manifest, options_of, write_all};

/// A project in a folder of its own that runs.
pub struct Live {
    pub folder: PathBuf,
    /// The text of its `src/main.rs`.
    pub source: String,
    pub asks: Sender<Ask>,
    news: Receiver<News>,
    session: Cell<Option<JoinHandle<Result<i32, String>>>>,
}

/// The first starts build players, several at once.
pub const TIME_TO_START: Duration = Duration::from_secs(400);
/// A test that gets what it waits for takes no longer. A computer with much else
/// to do takes many times as long as one that rests.
pub const TIME_TO_CHANGE: Duration = Duration::from_secs(60);

impl Live {
    pub fn start(name: &str, source: &str) -> Live {
        Live::start_with(name, source, "")
    }

    /// `dependencies`: lines for its `Cargo.toml`.
    pub fn start_with(name: &str, source: &str, dependencies: &str) -> Live {
        let live = Live::begin(name, source, dependencies);
        live.until_ready();
        live
    }

    /// Starts it, and waits for nothing.
    pub fn begin(name: &str, source: &str, dependencies: &str) -> Live {
        Live::begin_with(name, source, dependencies, |_| {})
    }

    /// `change`: what is other than `begin` has it.
    pub fn begin_with(name: &str, source: &str, dependencies: &str, change: impl FnOnce(&mut Settings)) -> Live {
        let folder: PathBuf = folder_of(name);
        write_all(&folder, &[("Cargo.toml", &manifest(name, dependencies)), ("src/main.rs", source)]);
        let (asks, waiting) = mpsc::channel();
        let (to, news) = mpsc::channel();
        let mut settings = Settings { options: options_of(&folder), skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), reads_output: true, outlives_program: true, ..Settings::default() };
        change(&mut settings);
        forget_older_runs(&settings.options);
        let session = std::thread::spawn(move || session::run(settings, Some(waiting), move |one| _ = to.send(one)));
        Live { folder, source: source.to_string(), asks, news, session: Cell::new(Some(session)) }
    }

    /// Waits until the program runs and takes changes. One from last time runs
    /// before anything else is said, and takes them when the project is read.
    pub fn until_ready(&self) {
        let mut has_step: bool = false;
        self.until(TIME_TO_START, |news| {
            has_step |= matches!(news, News::Step(_));
            matches!(news, News::ChangesWait(None)) || has_step && matches!(news, News::Started { .. })
        });
    }

    /// Waits until a program from last time takes changes.
    pub fn until_read(&self) {
        self.until(TIME_TO_START, |news| matches!(news, News::ChangesWait(None)));
    }

    /// Waits for the first news that `is_it` says yes to.
    #[track_caller]
    pub fn until(&self, limit: Duration, mut is_it: impl FnMut(&News) -> bool) -> News {
        let started: Instant = Instant::now();
        let mut seen: Vec<News> = Vec::new();
        while let Some(left) = limit.checked_sub(started.elapsed()) {
            match self.news.recv_timeout(left) {
                Ok(one) if is_it(&one) => return one,
                Ok(one) => seen.push(one),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => panic!("the session is over: {:?}", self.session.take().map(|session| session.join())),
            }
        }
        panic!("it never came. Before that: {:#?}", seen.iter().rev().take(20).rev().collect::<Vec<_>>());
    }

    /// All it still says, for one that ends by itself.
    pub fn until_over(&self) -> Vec<News> {
        let mut all: Vec<News> = Vec::new();
        loop {
            match self.news.recv_timeout(TIME_TO_START) {
                Ok(one) => all.push(one),
                Err(RecvTimeoutError::Disconnected) => return all,
                Err(RecvTimeoutError::Timeout) => panic!("it goes on. Before that: {all:#?}"),
            }
        }
    }

    #[track_caller]
    pub fn until_printed(&self, words: &str) -> String {
        match self.until(TIME_TO_CHANGE, |news| matches!(news, News::Printed { line, .. } if line.contains(words))) {
            News::Printed { line, .. } => line,
            _ => unreachable!(),
        }
    }

    /// Writes `new` in the place of `old`, as an editor that has not saved.
    pub fn edit(&mut self, old: &str, new: &str) {
        assert_eq!(self.source.matches(old).count(), 1, "`{old}`");
        self.source = self.source.replace(old, new);
        self.asks.send(Ask::SetText { file: self.folder.join("src/main.rs"), text: self.source.clone() }).unwrap();
    }

    /// What the session returns as it ends by itself.
    pub fn code(&self) -> Result<i32, String> {
        self.session.take().expect("it runs").join().expect("it does not panic")
    }

    pub fn until_changed(&self) {
        self.until(TIME_TO_CHANGE, |news| matches!(news, News::Changed { .. }));
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        _ = self.asks.send(Ask::Quit);
        if let Some(session) = self.session.take() {
            _ = session.join();
        }
    }
}

/// Has the project's first start in this process be one without a program from
/// an earlier run of the tests.
///
/// Needed because that program runs at once: what it prints only at its start is
/// there before the test listens.
fn forget_older_runs(options: &Options) {
    static STARTED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    if STARTED.lock().unwrap().insert(options.folder.clone()) {
        Last::forget(options);
    }
}

/// What cargo says about the project's crates now.
pub fn answer_of(project: &mut Project) -> Result<NewCrates, String> {
    let mut answer = None;
    project.question(Some(env!("CARGO_BIN_EXE_rinko").as_ref())).ask(&|_| {}, |new| answer = Some(new));
    answer.expect("it has an answer")
}

/// The number behind the first `=`.
pub fn number_in(line: &str) -> u32 {
    line.split('=').nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|word| word.parse().ok()).unwrap_or_else(|| panic!("no number in `{line}`"))
}
