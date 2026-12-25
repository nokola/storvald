//! What the program that runs can't show of the edits since its start.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use rinko_player::message::Target;

use super::News;
use crate::project::MayBeLate;

#[derive(Default)]
pub struct NotShown {
    /// The names of what ran at the start.
    ran: BTreeSet<String>,
    /// The names in code that may have run already, or still runs.
    may_be_late: BTreeMap<Target, BTreeSet<String>>,
    /// The part of it that has, as the program says.
    late: Vec<Target>,
    told: Vec<String>,
}

impl NotShown {
    pub fn add(&mut self, ran: Vec<String>, may_be_late: Vec<MayBeLate>) {
        if !ran.is_empty() {
            // Who edits the same function again is told again.
            self.told.clear();
        }
        self.ran.extend(ran);
        for MayBeLate { code, names } in may_be_late {
            self.may_be_late.entry(code).or_default().extend(names);
        }
    }

    pub fn hear_late(&mut self, late: Vec<Target>) {
        self.late = late;
    }

    /// Another program starts, with all edits.
    pub fn clear(&mut self) {
        *self = NotShown { told: mem::take(&mut self.told), ..NotShown::default() };
    }

    pub fn names(&self) -> Vec<String> {
        let late = self.late.iter().filter_map(|code| self.may_be_late.get(code)).flatten();
        self.ran.iter().chain(late).collect::<BTreeSet<&String>>().into_iter().cloned().collect()
    }

    /// `None`: it is what was told last.
    pub fn news(&mut self) -> Option<News> {
        let names: Vec<String> = self.names();
        (names != self.told).then(|| {
            self.told.clone_from(&names);
            News::ShowsAtNextStart(names)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a button stays although the thread has left the old code, or is
    /// there before anybody knows that a thread is in it.
    #[test]
    fn code_that_may_have_run_is_told_of_while_it_is_too_late() {
        let shows = |names: &[&str]| Some(News::ShowsAtNextStart(names.iter().map(ToString::to_string).collect()));
        let fight: Target = Target::Function("game::fight".into());
        let mut not_shown = NotShown::default();
        not_shown.add(Vec::new(), vec![MayBeLate { code: fight, names: vec!["fight".to_string()] }]);
        assert_eq!(not_shown.news(), None);
        not_shown.hear_late(vec![fight]);
        assert_eq!(not_shown.news(), shows(&["fight"]));
        not_shown.add(vec!["main".to_string()], Vec::new());
        assert_eq!((not_shown.news(), not_shown.news()), (shows(&["fight", "main"]), None));
        not_shown.hear_late(Vec::new());
        assert_eq!(not_shown.news(), shows(&["main"]));
        not_shown.clear();
        assert_eq!((not_shown.news(), not_shown.news()), (shows(&[]), None));
    }
}
