//! Has the crates join that were left out when the project was opened
//! (`project::LeftOutWork`): beside the edits, or once nothing has happened for a
//! while.
//!
//! Needed before anybody edits, too: the first mistake would wait for all of them.

use std::mem;
use std::sync::mpsc::Sender;

use super::{Event, News, Opened, READS_LEFT_OUT, Session};
use crate::refusal::caught;

impl<N: Fn(News) + Send + Sync + Clone + 'static> Session<N> {
    pub(super) fn has_left_out_to_read(&self) -> bool {
        !self.is_reading_left_out && self.project.as_ref().is_some_and(|one| one.project.has_left_out())
    }

    /// Goes on with reading the crates that were left out, on another thread, up
    /// to `Event::LeftOut`. `may_join`: see `Project::left_out_work`.
    pub(super) fn read_left_out(&mut self, may_join: bool) {
        let has_rest: bool = self.has_left_out_to_read();
        let Some(Opened { project, .. }) = self.project.as_mut().filter(|_| has_rest) else { return };
        match project.left_out_work(may_join) {
            Ok(Some(work)) => {
                let events: Sender<Event> = self.events.clone();
                self.is_reading_left_out = true;
                // Where it panics it would do so again: an edit finds out more.
                std::thread::spawn(move || _ = events.send(Event::LeftOut(caught(|| Ok(work.run())).unwrap_or(true))));
            }
            Ok(None) => {}
            Err(why) => self.read_anew(why),
        }
    }

    pub(super) fn take_left_out(&mut self, is_done: bool) -> Result<(), String> {
        self.is_reading_left_out = false;
        if let Some(Opened { project, .. }) = &mut self.project {
            project.left_out_done(is_done);
            // The next start can go by what this one used.
            self.is_kept &= project.has_left_out();
        }
        if !self.waits_for_left_out {
            return Ok(());
        }
        match self.has_left_out_to_read() {
            true => self.read_left_out(true),
            false => self.show()?,
        }
        Ok(())
    }

    /// Shows the last edit when the crates that were left out are there.
    pub(super) fn wait_for_left_out(&mut self) {
        if !mem::replace(&mut self.waits_for_left_out, true) {
            (self.on_news)(News::ChangesWait(Some(READS_LEFT_OUT.to_string())));
        }
        self.read_left_out(true);
    }

    pub(super) fn stop_waiting_for_left_out(&mut self) {
        self.echoes.drain(..).for_each(|number| self.door.answered(number, String::new(), true));
        if mem::take(&mut self.waits_for_left_out) && !self.is_asking {
            (self.on_news)(News::ChangesWait(None));
        }
    }
}
