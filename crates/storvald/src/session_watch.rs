//! Follows the sessions of Claude Code that run in a project, on a thread,
//! for "Working on" in the side pane.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use turbodot::Waker;

use crate::claude_code::{LiveSession, RunsIn, is_in_project};
use crate::conversations::{Conversations, Kept};
use crate::programs::Programs;

/// How long the thread rests between two looks: while the person works in
/// Storvald, and while they are in another window.
const LOOK_EVERY: Duration = Duration::from_secs(2);
const LOOK_EVERY_WHEN_AWAY: Duration = Duration::from_secs(15);

/// How often it checks meanwhile whether the person came back.
const STEP: Duration = Duration::from_millis(250);

/// What a look finds in a project.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Look {
    /// The sessions that run.
    pub live: Vec<LiveSession>,
    /// The conversations Claude Code keeps, but those of `live`.
    pub kept: Vec<Kept>,
}

/// The thread that looks, for as long as this is kept.
pub struct SessionWatch {
    looks: Receiver<Look>,
    is_away: Arc<AtomicBool>,
    /// Dropped with this, it ends the thread.
    _ends: Sender<()>,
}

impl SessionWatch {
    /// Looks every two seconds at which sessions `programs` has in
    /// `project`, and which conversations `claude_folder` keeps of it
    /// (`None`: not looked at), and wakes the window with `waker` when that is
    /// something else than before.
    ///
    /// Needed on a thread: a look starts a program, which takes some 200 ms.
    /// The window draws a frame for a change alone, and none for a look that
    /// found what the last one did.
    pub fn start(programs: Arc<dyn Programs>, project: PathBuf, claude_folder: Option<PathBuf>, waker: Waker) -> SessionWatch {
        let (to_page, looks) = mpsc::channel();
        let (ends, ended): (Sender<()>, Receiver<()>) = mpsc::channel();
        let is_away: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let is_away_now: Arc<AtomicBool> = is_away.clone();
        // An error: the OS has no thread to give. The list then stays as it
        // is.
        let _ = std::thread::Builder::new().name("storvald-sessions".to_string()).spawn(move || {
            let mut last: Option<Look> = None;
            let mut conversations: Conversations = Conversations::default();
            // Asked once a session: the answer takes a list of every program
            // on the PC, and stays true.
            let mut over: HashMap<(u32, u64), Vec<u32>> = HashMap::new();
            loop {
                // No list: `claude` is not installed, or did not answer. What
                // was known stays.
                if let Ok(mut live) = programs.sessions() {
                    live.retain(|session| is_in_project(&session.folder, &project));
                    for session in live.iter_mut().filter(|session| session.runs_in == RunsIn::Storvald) {
                        session.over = over.entry((session.pid, session.started_ms)).or_insert_with(|| programs.programs_over(session.pid)).clone();
                    }
                    let running: HashSet<&str> = live.iter().map(|session| session.id.as_str()).collect();
                    let kept: Vec<Kept> = claude_folder.as_deref().map(|folder| conversations.of_project(folder, &project, &running)).unwrap_or_default();
                    let look: Look = Look { live, kept };
                    if last.as_ref() != Some(&look) {
                        last = Some(look.clone());
                        if to_page.send(look).is_err() {
                            return;
                        }
                        waker.wake();
                    }
                }
                let mut rested: Duration = Duration::ZERO;
                while rested < if is_away_now.load(Ordering::Relaxed) { LOOK_EVERY_WHEN_AWAY } else { LOOK_EVERY } {
                    if !matches!(ended.recv_timeout(STEP), Err(RecvTimeoutError::Timeout)) {
                        return;
                    }
                    rested += STEP;
                }
            }
        });
        SessionWatch { looks, is_away, _ends: ends }
    }

    /// The person is in another window (`true`), or back: looks are rarer
    /// meanwhile.
    ///
    /// Needed because each look starts a program: all day behind a browser,
    /// they would keep a part of the processor busy for nobody.
    pub fn set_away(&self, is_away: bool) {
        self.is_away.store(is_away, Ordering::Relaxed);
    }

    /// What the last look found when that changed since the last call, `None`
    /// otherwise.
    pub fn take(&self) -> Option<Look> {
        self.looks.try_iter().last()
    }
}
