//! What a page knows of the program's new versions, and asks of them
//! (`host.updates`). The host carries an ask out
//! (`Program::take_updates_ask`) and says what waits
//! (`Program::set_new_version`).
//!
//! Needed so a page downloads nothing and replaces no program: the loop does
//! (cargo feature `updates`), and a test says that a version waits and sees
//! what was asked, with no network and the same every run.

/// Where a program's new versions come from, and what tells that they are its
/// maker's (`StartOptions::updates_from`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The folder on the web with the release's files:
    /// `https://example.com/moon-lander`. `cargo turbodot release` makes them.
    pub address: String,
    /// The public half of the key the release is signed with: ed25519.
    pub public_key: [u8; 32],
    /// The number of this program's build. A release with a larger one is a
    /// new version.
    pub build: u64,
}

impl Release {
    /// The release at `address`, for the build whose number is `build`:
    /// `option_env!("MOON_LANDER_BUILD")`, which the build that makes a release
    /// sets.
    ///
    /// Returns `None` with no number: a program its maker built to try it takes
    /// no update.
    pub fn of_build(build: Option<&str>, address: &str, public_key: [u8; 32]) -> Option<Release> {
        Some(Release { address: address.to_string(), public_key, build: build?.trim().parse().ok()? })
    }
}

/// A new version of the program that waits for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersion {
    /// What its maker calls it: "0.7.0".
    pub version: String,
    /// The number of its build.
    pub build: u64,
    /// What changed, in Markdown: the changelog from this version's heading on.
    /// `None`: its release does not say, or its changelog did not come.
    pub changes: Option<String>,
}

/// One thing a page asked about the program's versions, for the host to carry
/// out: what `Program::take_updates_ask` returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdatesAsk {
    /// Put the version that waits in this one's place, and start it.
    Install,
    /// The same with the version before this one.
    GoBack,
    /// Look for a new version now, whenever the last look was.
    LookNow,
    /// Look in the release at this address from now on. `None`: nowhere.
    LookIn(Option<String>),
}

/// The program's versions, as a page sees them: `host.updates`.
///
/// A build without the cargo feature `updates`, and Android, where the store
/// updates a program, never have one.
pub struct Updates<'a> {
    pub(crate) state: &'a mut UpdatesState,
}

impl Updates<'_> {
    /// The new version that waits: downloaded, checked, and one press away.
    /// The window wakes when it comes, so a page asks in its `frame`.
    pub fn ready(&self) -> Option<&NewVersion> {
        self.state.ready.as_ref()
    }

    /// Puts the version that waits in this one's place, closes the window and
    /// opens it again as the new version. As the person closes it, but that no
    /// page is asked (`Page::may_close`): each page and the state hear
    /// `quitting`.
    ///
    /// When the OS refuses, the window stays and `problem` says why.
    pub fn install(&mut self) {
        self.ask(UpdatesAsk::Install);
    }

    /// Whether the version before this one is still there: `go_back` starts it.
    pub fn has_version_before(&self) -> bool {
        self.state.has_version_before
    }

    /// Goes back to the version before this one, as `install` goes on. The one
    /// that runs then waits as the new one.
    pub fn go_back(&mut self) {
        self.ask(UpdatesAsk::GoBack);
    }

    /// Looks for a new version now. With no ask the program looks once its
    /// window shows, and every six hours.
    pub fn look_now(&mut self) {
        self.ask(UpdatesAsk::LookNow);
    }

    /// Looks in the release at `address` from now on, and at once: the person
    /// picked "beta". `None`: nowhere. A version that waits waits no more.
    ///
    /// Gotcha: for this run. A program keeps the pick with its settings, and
    /// starts with that address (`StartOptions::updates_from`).
    pub fn look_in(&mut self, address: Option<&str>) {
        self.state.ready = None;
        self.ask(UpdatesAsk::LookIn(address.map(str::to_string)));
    }

    /// Why the last `install` or `go_back` did nothing, for a person to read.
    pub fn problem(&self) -> Option<&str> {
        self.state.problem.as_deref()
    }

    fn ask(&mut self, ask: UpdatesAsk) {
        self.state.problem = None;
        self.state.to_take.push(ask);
    }
}

/// What the program knows of its versions, and what its pages asked.
#[derive(Default)]
pub(crate) struct UpdatesState {
    pub(crate) ready: Option<NewVersion>,
    pub(crate) has_version_before: bool,
    pub(crate) problem: Option<String>,
    /// Asks the host has not taken yet, oldest first. Grows at the first ask:
    /// a program that never asks allocates nothing.
    pub(crate) to_take: Vec<UpdatesAsk>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a build of the maker's own, with no number, looks for updates.
    #[test]
    fn a_program_with_no_number_takes_no_update() {
        let of_build = |build: Option<&str>| Release::of_build(build, "https://example.com/moon", [1; 32]).map(|release| release.build);
        assert_eq!((of_build(Some("428\n")), of_build(None), of_build(Some("")), of_build(Some("v7"))), (Some(428), None, None, None));
    }
}
