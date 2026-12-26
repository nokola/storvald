//! Reads the project and asks cargo about its crates, while the program runs on.

use std::mem;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use rinko_talk::BUILDS_SCRIPTS;

use super::{CANT_READ, Event, News, Opened, READS_AGAIN, Session, news_of};
use crate::project::{CRATES_REBUILT, LiveTexts, NewCrates, Opening, Project, Start, Update};
use crate::refusal::or_fault;
use crate::watch::Watch;

impl<N: Fn(News) + Send + Sync + Clone + 'static> Session<N> {
    /// Reads the project on another thread, up to `Event::Read`. `texts`: the
    /// source of the program that runs, if one does.
    pub(super) fn read_project(&mut self, texts: Option<LiveTexts>) {
        let (settings, events, on_news) = (self.settings.clone(), self.events.clone(), self.on_news.clone());
        let (runs, last): (bool, Option<Start>) = (self.player.is_some(), self.last.clone());
        self.is_read_behind = runs;
        std::thread::spawn(move || {
            let on_step = |opening: Opening<'_>| on_news(news_of(opening, runs));
            let read = || {
                let mut project = Project::open_as_it_was(&settings.options, settings.skipper.as_deref(), texts.as_ref(), &on_step)?;
                let mut update: Update = project.update();
                if let Some(last) = &last {
                    update = project.check_left_out(last, update)?;
                }
                Ok(Box::new((project, update)))
            };
            // After a panic the session would wait for the project for ever.
            _ = events.send(Event::Read(or_fault(read, CANT_READ)));
        });
    }

    /// The project is read: from now on changes show.
    pub(super) fn take_project(&mut self, (mut project, mut update): (Project, Update)) -> Result<(), String> {
        let events: Sender<Event> = self.events.clone();
        let mut watch = Watch::new(move |path| _ = events.send(Event::File(path)))?;
        watch.follow(project.watched());
        let last: Option<Start> = self.last.take();
        // `Some(false)`: the program that runs is of another player.
        let goes_on: Option<bool> = last.map(|last| project.goes_on_from(last)).transpose()?;
        // From here on `watch` tells what changes.
        let changed: Vec<PathBuf> = project.look_again();
        // It may be as it was again. Before what an editor has: that was typed with
        // the program in view.
        self.starts_over &= goes_on.is_some() && project.has_edited_rust();
        let unsaved: Vec<(PathBuf, String)> = self.project.as_ref().map(|old| old.project.unsaved()).unwrap_or_default();
        unsaved.into_iter().chain(self.texts.drain(..)).for_each(|(file, text)| project.set_text(&file, text));
        // Whether the edits have a mistake, `show` finds out.
        if (project.has_mistake() || project.has_edits()) && let Some(why) = self.why_anew.take() {
            project.start_again_for(why);
            update.is_held = true;
        }
        let is_newer: bool = project.has_edits() || !changed.is_empty();
        let is_behind: bool = project.is_behind();
        self.project = Some(Opened { project, watch });
        self.compile_later();
        self.is_kept = goes_on == Some(true) && !is_behind;
        // Those of the old source can be fixed since.
        if !is_newer {
            self.tell_mistakes(&update);
        }
        let mut has_to_start: bool = false;
        match (goes_on, &mut self.player) {
            // The program goes on. It starts again in `tell`, with the first update
            // without a mistake.
            (None, _) if update.is_held => {}
            (None, _) if self.why_anew.is_some() => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why: self.why_anew.take().unwrap_or_default() });
                self.start()?;
            }
            (None, _) => self.start_and_say()?,
            // It ended before.
            (Some(_), None) => {}
            (Some(true), Some(_)) => {}
            (Some(false), Some(_)) => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why: CRATES_REBUILT.into() });
                // It starts with what changed since: the old source may call
                // what the new crates no longer have.
                self.end_program();
                has_to_start = true;
            }
        }
        let has_edits: bool = is_newer && self.note_files(&changed);
        if has_edits || (is_behind && self.player.is_some() && !self.is_asking && self.why_anew.is_none()) {
            self.show()?;
        } else if is_newer {
            self.tell_mistakes(&update);
        }
        // `show` starts it only when there is other code.
        if has_to_start && self.player.is_none() { self.start() } else { Ok(()) }
    }

    /// Asks cargo about the crates on another thread, up to `Event::Crates`.
    pub(super) fn ask_cargo(&mut self) {
        let Some(Opened { project, .. }) = &mut self.project else { return };
        self.asks_again = self.is_asking;
        if mem::replace(&mut self.is_asking, true) {
            return;
        }
        let question = project.question(self.settings.skipper.as_deref());
        if !project.going_live().is_empty() {
            (self.on_news)(News::GoesLive(project.going_live().to_vec()));
        }
        // It would have this one wait.
        self.quiet_compile.put_off(None);
        let is_for_scripts: bool = !project.has_other_player();
        let (events, on_news) = (self.events.clone(), self.on_news.clone());
        std::thread::spawn(move || {
            let on_step = |opening: Opening<'_>| match opening {
                Opening::Step(_) if is_for_scripts => on_news(News::ChangesWait(Some(BUILDS_SCRIPTS.to_string()))),
                opening => on_news(news_of(opening, true)),
            };
            let tell = |answer: Result<NewCrates, String>| _ = events.send(Event::Crates(answer.map(Box::new)));
            let ask = || {
                question.ask(&on_step, tell);
                Ok(())
            };
            if let Err(why) = or_fault(ask, "Rinko can't read the crates of your project because of a fault in Rinko") {
                tell(Err(why));
            }
        });
    }

    pub(super) fn take_crates(&mut self, crates: Result<Box<NewCrates>, String>) -> Result<(), String> {
        self.is_asking = false;
        let Some(Opened { project, .. }) = &mut self.project else { return Ok(()) };
        let taken: Result<(), String> = or_fault(|| project.take_crates(crates.map(|crates| *crates)), READS_AGAIN);
        if let Err(why) = taken {
            self.read_anew(why);
            return Ok(());
        }
        let asks_again: bool = (mem::take(&mut self.asks_again) || project.lacks_scripts()) && project.has_other_crates_after();
        if asks_again && project.has_other_player() {
            self.ask_cargo();
            return Ok(());
        }
        self.compile_later();
        self.show()?;
        if asks_again {
            self.ask_cargo();
        } else if !self.waits_for_left_out {
            (self.on_news)(News::ChangesWait(None));
        }
        Ok(())
    }

    /// Reads the project once more, for this reason. The program starts again
    /// with it, once the source has no mistake.
    pub(super) fn read_anew(&mut self, why: String) {
        if self.why_anew.is_none() {
            if let Some(Opened { project, .. }) = &self.project {
                self.settings.options.changed = project.changed();
            }
            self.quiet_compile.put_off(None);
            self.read_project(None);
            self.why_anew = Some(why);
        }
    }
}
