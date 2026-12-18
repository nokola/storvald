//! Follows the sessions of Claude Code that run in a project, on a thread,
//! for "Working on" in the side pane.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::path::PathBuf;
use std::time::Duration;

use crate::claude_code::{LiveSession, is_in_project};
use crate::programs::Programs;

/// Has the window draw a frame, from any thread. Nothing to call in a test,
/// which draws its frames itself.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// How long the thread rests between two looks: while the person works in
/// Storvald, and while they are in another window.
const LOOK_EVERY: Duration = Duration::from_secs(2);
const LOOK_EVERY_WHEN_AWAY: Duration = Duration::from_secs(15);

/// How often it checks meanwhile whether the person came back.
const STEP: Duration = Duration::from_millis(250);

/// The thread that looks, for as long as this is kept.
pub struct SessionWatch {
    lists: Receiver<Vec<LiveSession>>,
    is_away: Arc<AtomicBool>,
    /// Dropped with this, it ends the thread.
    _ends: Sender<()>,
}

impl SessionWatch {
    /// Looks every two seconds at which sessions `programs` has in
    /// `project`, and calls `wake` when the list is another one.
    ///
    /// Needed on a thread: a look starts a program, which takes some 200 ms.
    /// The window draws a frame for a change alone, and none for a look that
    /// found what the last one did.
    pub fn start(programs: Arc<dyn Programs>, project: PathBuf, wake: Option<Wake>) -> SessionWatch {
        let (to_page, lists) = mpsc::channel();
        let (ends, ended): (Sender<()>, Receiver<()>) = mpsc::channel();
        let is_away: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let is_away_now: Arc<AtomicBool> = is_away.clone();
        // An error: the OS has no thread to give. The list then stays as it
        // is.
        let _ = std::thread::Builder::new().name("storvald-sessions".to_string()).spawn(move || {
            let mut last: Option<Vec<LiveSession>> = None;
            loop {
                // No list: `claude` is not installed, or did not answer. What
                // was known stays.
                if let Ok(mut sessions) = programs.sessions() {
                    sessions.retain(|session| is_in_project(&session.folder, &project));
                    if last.as_ref() != Some(&sessions) {
                        last = Some(sessions.clone());
                        if to_page.send(sessions).is_err() {
                            return;
                        }
                        if let Some(wake) = &wake {
                            wake();
                        }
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
        SessionWatch { lists, is_away, _ends: ends }
    }

    /// The person is in another window (`true`), or back: looks are rarer
    /// meanwhile.
    ///
    /// Needed because each look starts a program: all day behind a browser,
    /// they would keep a part of the processor busy for nobody.
    pub fn set_away(&self, is_away: bool) {
        self.is_away.store(is_away, Ordering::Relaxed);
    }

    /// The list when it changed since the last call, `None` otherwise.
    pub fn take(&self) -> Option<Vec<LiveSession>> {
        self.lists.try_iter().last()
    }
}
