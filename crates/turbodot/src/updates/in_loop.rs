//! The window's loop finds a program's new versions and puts them in place
//! (`StartOptions::updates_from`, `host.updates`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{ProgramFile, Release, UpdateCheck, UpdatesAsk, delete_old_programs, restart_when_closed};
use crate::{NewVersion, Program, Waker};

/// What the loop keeps of it.
pub(crate) struct LoopUpdates {
    own: Arc<dyn ProgramFile>,
    /// The program's data folder.
    data: PathBuf,
    waker: Waker,
    /// The release the program started with. `None`: its new versions come
    /// from nowhere.
    from: Option<Release>,
    check: Option<Arc<UpdateCheck>>,
    /// A page said where to look, or to look now. In its first frame that is
    /// before `start`, which then leaves it at that.
    is_told: bool,
}

impl LoopUpdates {
    pub(crate) fn new(own: Arc<dyn ProgramFile>, from: Option<Release>, data: &Path, waker: Waker) -> LoopUpdates {
        LoopUpdates { own, data: data.to_path_buf(), waker, from, check: None, is_told: false }
    }

    /// The window shows: looks for a new version, on a thread, and deletes
    /// what earlier updates left. Nothing in a program with no release.
    pub(crate) fn start<A: crate::App>(&mut self, program: &mut Program<A>) {
        let Some(from) = self.from.clone() else { return };
        program.set_has_version_before(self.own.has_version_before());
        if !self.is_told {
            self.look_in(from, false);
        }
        // An error: the OS has no thread to give, and they go at a later start.
        let _ = std::thread::Builder::new().name("turbodot-old-programs".to_string()).spawn(delete_old_programs);
    }

    fn look_in(&mut self, release: Release, is_now: bool) {
        self.stop();
        self.check = Some(UpdateCheck::start(release, &self.data, Vec::new(), self.own.clone(), is_now, self.waker.clone()));
    }

    fn stop(&mut self) {
        if let Some(check) = self.check.take() {
            check.stop();
        }
    }

    /// A version that came since the last call.
    pub(crate) fn take_new_version(&self) -> Option<NewVersion> {
        self.check.as_ref().filter(|check| check.take_news())?.ready()
    }

    /// Carries out what a page asked.
    ///
    /// Returns whether another program is in this one's place: the window then
    /// closes, and it starts. Or why the OS refused.
    pub(crate) fn carry_out(&mut self, ask: UpdatesAsk) -> Result<bool, String> {
        match ask {
            UpdatesAsk::Install => self.own.swap_in()?,
            UpdatesAsk::GoBack => self.own.go_back()?,
            UpdatesAsk::LookNow => {
                self.is_told = true;
                let release: Option<Release> = self.check.as_ref().map(|check| check.release().clone()).or_else(|| self.from.clone());
                match release {
                    Some(release) => self.look_in(release, true),
                    None => log::warn!("TURBODOT_UPDATE there is no release to look in (StartOptions::updates_from)"),
                }
                return Ok(false);
            }
            UpdatesAsk::LookIn(None) => {
                self.is_told = true;
                self.stop();
                return Ok(false);
            }
            UpdatesAsk::LookIn(Some(address)) => {
                self.is_told = true;
                match &self.from {
                    Some(from) => self.look_in(Release { address, ..from.clone() }, true),
                    None => log::warn!("TURBODOT_UPDATE {address} is not looked in: the program has no key and no build's number (StartOptions::updates_from)"),
                }
                return Ok(false);
            }
        }
        restart_when_closed();
        Ok(true)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::start::tests::ui;

    /// A program's file in a test: it keeps what was asked of it.
    #[derive(Default)]
    pub(crate) struct StandIn {
        pub(crate) asked: Mutex<Vec<&'static str>>,
        /// Why the OS refuses. Empty: it does not.
        pub(crate) refuses: String,
    }

    impl StandIn {
        fn note(&self, what: &'static str) -> Result<(), String> {
            self.asked.lock().unwrap().push(what);
            if self.refuses.is_empty() { Ok(()) } else { Err(self.refuses.clone()) }
        }
    }

    impl ProgramFile for StandIn {
        fn prepare(&self, _program: &Path) -> Result<(), String> {
            self.note("prepare")
        }

        fn swap_in(&self) -> Result<(), String> {
            self.note("swap in")
        }

        fn has_version_before(&self) -> bool {
            true
        }

        fn go_back(&self) -> Result<(), String> {
            self.note("go back")
        }
    }

    /// Red when a press on Update swaps nothing, or the window closes though
    /// the OS refused.
    #[test]
    fn a_press_puts_another_version_in_place() {
        let own: Arc<StandIn> = Arc::new(StandIn::default());
        let mut updates: LoopUpdates = LoopUpdates::new(own.clone(), None, Path::new("."), Waker::with_no_loop());
        assert_eq!((updates.carry_out(UpdatesAsk::Install), updates.carry_out(UpdatesAsk::GoBack)), (Ok(true), Ok(true)));
        assert_eq!(*own.asked.lock().unwrap(), ["swap in", "go back"]);
        assert!(super::super::is_restart_asked());
        let mut refused: LoopUpdates = LoopUpdates::new(Arc::new(StandIn { refuses: "it is in use".to_string(), ..StandIn::default() }), None, Path::new("."), Waker::with_no_loop());
        assert_eq!(refused.carry_out(UpdatesAsk::Install), Err("it is in use".to_string()));
    }

    /// A data folder that can't be made: a file has none in it.
    ///
    /// Needed because a look that a test does not wait for writes there when it
    /// ends, after the test has.
    fn nowhere() -> PathBuf {
        std::env::current_exe().expect("the test program has a file").join("data")
    }

    /// Red when a program with no release looks somewhere, when "beta" is
    /// looked for with another key, or "off" goes on looking.
    #[test]
    fn a_page_picks_where_versions_come_from() {
        let data: PathBuf = nowhere();
        let updates = |from: Option<Release>| LoopUpdates::new(Arc::new(StandIn::default()), from, &data, Waker::with_no_loop());
        let looks_in = |updates: &LoopUpdates| updates.check.as_ref().map(|check| (check.release().address.clone(), check.release().public_key[0], check.release().build));
        let mut none: LoopUpdates = updates(None);
        assert_eq!((none.carry_out(UpdatesAsk::LookNow), none.carry_out(UpdatesAsk::LookIn(Some("http://127.0.0.1:1/beta".to_string()))), looks_in(&none)), (Ok(false), Ok(false), None));

        let mut some: LoopUpdates = updates(Some(Release { address: "http://127.0.0.1:1/stable".to_string(), public_key: [7; 32], build: 3 }));
        assert_eq!(some.carry_out(UpdatesAsk::LookNow), Ok(false));
        assert_eq!(looks_in(&some), Some(("http://127.0.0.1:1/stable".to_string(), 7, 3)));
        let before: Arc<UpdateCheck> = some.check.clone().expect("it looks");
        assert_eq!(some.carry_out(UpdatesAsk::LookIn(Some("http://127.0.0.1:1/beta".to_string()))), Ok(false));
        assert_eq!((looks_in(&some), before.is_stopped()), (Some(("http://127.0.0.1:1/beta".to_string(), 7, 3)), true));
        assert_eq!((some.carry_out(UpdatesAsk::LookIn(None)), looks_in(&some)), (Ok(false), None));
    }

    /// Red when what a page says in its first frame, "beta" or "off", is
    /// undone by the look every program starts with.
    #[test]
    fn a_pages_first_word_stays() {
        let data: PathBuf = nowhere();
        let looks_in_after = |ask: Option<UpdatesAsk>| {
            let mut program: Program<()> = Program::new(&ui::BUILT, (), crate::FileOnlyPage::new(&ui::loop_test_page::PAGE)).expect("the test page can be shown");
            let mut updates: LoopUpdates = LoopUpdates::new(Arc::new(StandIn::default()), Some(Release { address: "http://127.0.0.1:1/stable".to_string(), public_key: [7; 32], build: 3 }), &data, Waker::with_no_loop());
            if let Some(ask) = ask {
                assert_eq!(updates.carry_out(ask), Ok(false));
            }
            updates.start(&mut program);
            updates.check.as_ref().map(|check| check.release().address.rsplit('/').next().unwrap_or_default().to_string())
        };
        assert_eq!(looks_in_after(None).as_deref(), Some("stable"));
        assert_eq!(looks_in_after(Some(UpdatesAsk::LookIn(Some("http://127.0.0.1:1/beta".to_string())))).as_deref(), Some("beta"));
        assert_eq!(looks_in_after(Some(UpdatesAsk::LookIn(None))), None);
    }
}
