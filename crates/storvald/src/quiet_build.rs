//! The crates of a project, built before anyone waits for them: `rinko build`,
//! from the opening of a project that has run live before
//! (docs/todo-rinko.md/RK26). "Run live" in the project's tree says how far it
//! is.
//!
//! Needed because a first start takes minutes, and nearly all of them go into
//! the crates.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use rinko_talk::run::News;
use rinko_talk::{BUILDS_THE_CRATES, of_line};
use turbodot::Waker;

use crate::claude_code::as_on_disk;
use crate::live_line::LiveLine;
use crate::live_program::{LiveProgram, rinko_command};
use crate::live_run::Built;
use crate::programs::without_window;
use crate::rinko_pipes::{Heard, RinkoProcess, Talk};

/// What Rinko said so far.
#[derive(Default)]
struct Said {
    /// It builds crates. Never, when all of them are there.
    is_building: bool,
    built: Option<Built>,
    is_over: bool,
    version: u64,
}

impl Heard for Said {
    fn version_mut(&mut self) -> &mut u64 {
        &mut self.version
    }

    /// Takes in why it did not start, too: nobody waits for it.
    fn did_not_start(&mut self, why: String) {
        self.keep_line(why);
        self.end();
    }

    fn take(&mut self, line: &str) {
        match of_line(line) {
            Some(News::Step(step)) => (self.is_building, self.built) = (step == BUILDS_THE_CRATES, None),
            Some(News::Builds { done, of }) => self.built = Some(Built { done, of }),
            // Why the build failed, too: nobody asked for it, and a press on
            // "Run live" says it.
            _ => {}
        }
    }

    fn keep_line(&mut self, line: String) {
        log::debug!("STORVALD_BUILD {line}");
    }

    fn end(&mut self) {
        (self.is_building, self.is_over) = (false, true);
    }
}

/// A build of a project's crates. Dropped, it ends: what is built by then stays,
/// and the next one goes on from there.
pub struct QuietBuild {
    /// The project's folder, as its page has it.
    pub project: PathBuf,
    talk: Arc<Talk<Said>>,
    rinko: Arc<RinkoProcess>,
}

impl QuietBuild {
    /// Builds what `program` of the project in `project` needs to run live, with
    /// the Rinko in the file `rinko`. `waker` wakes the window when there is
    /// something new to show.
    pub fn start(rinko: &Path, program: &LiveProgram, project: &Path, waker: Waker) -> QuietBuild {
        let folder: PathBuf = as_on_disk(&program.folder);
        let mut command: Command = rinko_command(rinko, &["build", "--talk", &folder.display().to_string(), "--bin", &program.name], folder);
        // No low priority from here: Rinko sees to that, and keeps its own for the
        // moments in which other builds wait for it.
        without_window(&mut command);
        let talk: Arc<Talk<Said>> = Talk::waiting(0, waker);
        QuietBuild { project: project.to_path_buf(), rinko: RinkoProcess::start(command, talk.clone()), talk }
    }

    pub fn is_over(&self) -> bool {
        self.talk.said().is_over
    }

    /// What "Run live" says of it. `None`: it builds nothing now.
    pub fn line(&self) -> Option<LiveLine> {
        self.progress().map(LiveLine::of_build)
    }

    /// How many of the crates are built, where that is known. `None`: it builds
    /// nothing now.
    pub fn progress(&self) -> Option<Option<Built>> {
        let said = self.talk.said();
        said.is_building.then_some(said.built)
    }
}

impl Drop for QuietBuild {
    fn drop(&mut self) {
        self.talk.close();
        self.rinko.clone().end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when the tree says "building" with nothing to build, or after the
    /// end.
    #[test]
    fn only_a_build_is_told_of() {
        let mut said = Said::default();
        said.take(r#"{"step":"checking which crates your app uses"}"#);
        assert!(!said.is_building);
        said.take(r#"{"step":"building the crates your app uses"}"#);
        said.take(r#"{"builds":{"done":3,"of":10}}"#);
        assert_eq!((said.is_building, said.built), (true, Some(Built { done: 3, of: 10 })));
        said.take(r#"{"failed":"the disk is full"}"#);
        said.end();
        assert!(!said.is_building && said.is_over);
    }
}
