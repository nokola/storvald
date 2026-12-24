//! Has the crates join that were left out when the project was opened
//! (`project::RestWork`): beside the edits, from the first one on.

use std::mem;
use std::sync::mpsc::Sender;

use super::{Event, News, Opened, READS_THE_REST, Session};
use crate::refusal::caught;

impl<N: Fn(News) + Send + Sync + Clone + 'static> Session<N> {
    pub(super) fn has_rest_to_read(&self) -> bool {
        self.has_edit && !self.is_reading_rest && self.project.as_ref().is_some_and(|one| one.project.has_left_out())
    }

    /// Goes on with reading the crates that were left out, on another thread, up
    /// to `Event::Rest`. `may_join`: see `Project::rest_work`.
    pub(super) fn read_rest(&mut self, may_join: bool) {
        let has_rest: bool = self.has_rest_to_read();
        let Some(Opened { project, .. }) = self.project.as_mut().filter(|_| has_rest) else { return };
        match project.rest_work(may_join) {
            Ok(Some(work)) => {
                let events: Sender<Event> = self.events.clone();
                self.is_reading_rest = true;
                // Where it panics it would do so again: an edit finds out more.
                std::thread::spawn(move || _ = events.send(Event::Rest(caught(|| Ok(work.run())).unwrap_or(true))));
            }
            Ok(None) => {}
            Err(why) => self.read_anew(why),
        }
    }

    pub(super) fn take_rest(&mut self, is_done: bool) -> Result<(), String> {
        self.is_reading_rest = false;
        if let Some(Opened { project, .. }) = &mut self.project {
            project.rest_done(is_done);
            // The next start can go by what this one used.
            self.is_kept &= project.has_left_out();
        }
        if !self.waits_for_rest {
            return Ok(());
        }
        match self.has_rest_to_read() {
            true => self.read_rest(true),
            false => self.show()?,
        }
        Ok(())
    }

    /// Shows the last edit when the crates that were left out are there.
    pub(super) fn wait_for_rest(&mut self) {
        if !mem::replace(&mut self.waits_for_rest, true) {
            (self.on_news)(News::ChangesWait(Some(READS_THE_REST.to_string())));
        }
        self.read_rest(true);
    }

    pub(super) fn stop_waiting_for_rest(&mut self) {
        self.echoes.drain(..).for_each(|number| self.door.answered(number, String::new(), true));
        if mem::take(&mut self.waits_for_rest) && !self.is_asking {
            (self.on_news)(News::ChangesWait(None));
        }
    }
}
