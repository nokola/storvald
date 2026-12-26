//! Compiles again what is live only because its source changed (`Changed`), while
//! the program runs and nobody waits for anything. The next start has it compiled.
//! The program that runs stays as it is.
//!
//! Another Rinko does it, with `rinko build`: other programs go first, and it can
//! be ended at any moment. What is built by then stays, and the next one goes on
//! from there. Needed because one cargo at a time builds in the folder that all
//! projects share, and no save or start is to wait for this one.

use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use super::Settings;
use crate::build_folder::MOVED_TO;

#[derive(Default)]
pub(super) struct QuietCompile {
    /// When `go_on` has something to do.
    due: Option<Instant>,
    /// Ends with its standard input, too.
    rinko: Option<Child>,
}

impl QuietCompile {
    /// Has it start after this time, and not before: such a crate changed, or
    /// the session needs cargo itself. `None`: never.
    pub fn put_off(&mut self, time: Option<Duration>) {
        self.end();
        self.due = time.map(|time| Instant::now() + time);
    }

    /// `None`: nothing is to be compiled.
    pub fn goes_on_in(&self) -> Option<Duration> {
        Some(self.due?.saturating_duration_since(Instant::now()))
    }

    /// Starts it, and again as often as it had to make way for another Rinko.
    ///
    /// An error, here or in what is started, is for nobody: the crates stay live,
    /// and the session tells of the mistakes in them itself.
    pub fn go_on(&mut self, settings: &Settings) {
        let ended: Option<ExitStatus> = self.rinko.as_mut().and_then(|rinko| rinko.try_wait().ok().flatten());
        self.due = None;
        if ended.is_some_and(|ended| !has_made_way(ended)) {
            return;
        }
        if self.rinko.is_none() || ended.is_some() {
            self.rinko = settings.skipper.as_ref().and_then(|rinko| command(rinko, settings).spawn().ok());
        }
        self.due = settings.compiles_after.map(|time| Instant::now() + time);
    }

    /// What it does not have by now it never gets.
    fn end(&mut self) {
        self.due = None;
        if let Some(mut rinko) = self.rinko.take() {
            // An error: it is over.
            _ = rinko.kill();
            _ = rinko.wait();
        }
    }
}

impl Drop for QuietCompile {
    fn drop(&mut self) {
        self.end();
    }
}

/// Whether `children::end_all` ended it. All else ends with 0 or 1.
fn has_made_way(ended: ExitStatus) -> bool {
    !matches!(ended.code(), Some(0 | 1))
}

fn command(rinko: &PathBuf, settings: &Settings) -> Command {
    let options = &settings.options;
    let mut command = Command::new(rinko);
    command.args(["rinko", "build", "--talk"]).arg(&options.folder);
    options.program.iter().for_each(|name| _ = command.args(["--bin", name]));
    if !options.features.is_empty() {
        command.args(["--features", &options.features.join(",")]);
    }
    command.envs(options.builds_in.iter().map(|folder| (MOVED_TO, folder)));
    command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}
