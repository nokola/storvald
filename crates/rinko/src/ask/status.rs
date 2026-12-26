//! What there is to say of a session: it hears the news as whoever runs Rinko
//! does, and tells them in a few lines.

use std::fmt::Write as _;
use std::mem;
use std::path::Path;
use std::time::Instant;

use rinko_talk::Panic;

use super::from_folder;
use crate::project::{Mistake, MistakeKind, listed};
use crate::session::News;

/// Why the program started again, with what it held forgotten.
#[derive(Debug)]
pub struct StartedAgain {
    /// The types that changed, and why it couldn't keep its values.
    changed: Vec<String>,
    why: String,
    /// The change it started again for is told of next. Otherwise it was told
    /// of before.
    is_change_due: bool,
    /// Whoever asks has heard of it.
    pub is_told: bool,
}

impl StartedAgain {
    pub fn told(&mut self) -> String {
        self.is_told = true;
        let names: Vec<String> = self.changed.iter().map(|name| format!("`{name}`")).collect();
        match names.as_slice() {
            [] => format!("The program started again, because {}.", self.why),
            names => format!("The program started again, because {} changed and Rinko couldn't keep the program's values: {}.", names.join(", "), self.why),
        }
    }
}

/// What the session's news come to.
#[derive(Debug, Default)]
pub struct Status {
    /// What it is at while it opens the project.
    pub step: Option<String>,
    /// What it is at while the program runs already, with the code it had when
    /// it ran last: a change waits until that is done.
    pub changes_wait: Option<String>,
    /// The program stands still, without the last change.
    pub is_behind: bool,
    /// The project is read. What waits after that waits for its crates.
    pub is_read: bool,
    pub runs: bool,
    /// The program runs as cargo builds it: no save changes it.
    pub runs_as_built: bool,
    /// The last program ended, with this code.
    pub ended: Option<Option<i32>>,
    /// How many functions the last change had, and when it came.
    pub changed: Option<(usize, Instant)>,
    /// See `News::ShowsAtNextStart`.
    pub shows_at_next_start: Vec<String>,
    /// The program started again for the last change.
    pub started_again: Option<StartedAgain>,
    pub mistakes: Vec<Mistake>,
    pub is_held: bool,
    /// What the program said last, until the next change.
    pub panic: Option<Panic>,
    pub panic_count: usize,
    pub failed: Option<String>,
    /// See `News::Fault`. Until the next change.
    pub fault: Option<String>,
}

impl Status {
    pub fn hear(&mut self, news: &News) {
        match news {
            News::Step(step) => self.step = Some(step.clone()),
            // Without a step before it, it is the program of last time.
            News::Started { .. } => self.is_read |= self.step.take().is_some(),
            News::ChangesWait(step) => {
                self.is_read |= step.is_none();
                self.changes_wait = step.clone();
            }
            News::IsBehind(is_behind) => self.is_behind = *is_behind,
            News::Changed { functions, .. } => {
                (self.changed, self.panic, self.failed, self.fault) = (Some((*functions, Instant::now())), None, None, None);
                if !self.started_again.as_mut().is_some_and(|again| mem::take(&mut again.is_change_due)) {
                    self.started_again = None;
                }
            }
            News::ShowsAtNextStart(names) => self.shows_at_next_start.clone_from(names),
            News::StartsAgain { changed, why } => {
                self.started_again = Some(StartedAgain { changed: changed.clone(), why: why.clone(), is_change_due: !changed.is_empty(), is_told: false });
            }
            News::Mistakes { mistakes, is_held } => (self.mistakes, self.is_held, self.failed) = (mistakes.clone(), *is_held, None),
            News::Panicked(panic) => {
                self.panic_count += 1;
                self.panic = Some(panic.clone());
            }
            News::Ended { code } => self.ended = Some(*code),
            News::Failed(why) => self.failed = Some(why.clone()),
            News::Fault(what) => self.fault = Some(what.clone()),
            News::LostConnection => self.failed = Some("Rinko lost the connection to the program. Ask `start again`".to_string()),
            News::CargoSays(_) | News::Builds { .. } | News::GoesLive(_) | News::Printed { .. } | News::Answered(_) => {}
        }
    }

    /// In a few lines, for who works in `folder`.
    pub fn told(&mut self, folder: &Path) -> String {
        if self.runs_as_built {
            return match (&self.step, self.ended.filter(|_| !self.runs)) {
                (Some(_), _) => "Cargo builds the program. It runs without hot reload.".to_string(),
                (None, None) => "The program runs without hot reload. Ask `start again` after a change.".to_string(),
                (None, Some(Some(code))) => format!("The program ended with {code}. Ask `start again`."),
                (None, Some(None)) => "The program crashed. Ask `start again`.".to_string(),
            };
        }
        let mut out: String = match (self.runs, self.ended) {
            (true, _) => "The program runs".to_string(),
            (false, Some(Some(code))) => format!("The program ended with {code}. Save a change or ask `start again`"),
            (false, _) => "The program crashed. Save a change or ask `start again`".to_string(),
        };
        match self.changed {
            Some((functions, at)) => _ = writeln!(out, ". Last change {} s ago, {functions} functions.", at.elapsed().as_secs()),
            None => out.push_str(". No change since the start.\n"),
        }
        if let Some(again) = &mut self.started_again {
            _ = writeln!(out, "{}", again.told());
        }
        if !self.shows_at_next_start.is_empty() {
            _ = writeln!(out, "Your change in {} shows once you ask `start again`: the program that runs goes on without it.", listed(&self.shows_at_next_start));
        }
        if let Some(step) = &self.changes_wait {
            _ = match self.is_read {
                true => writeln!(out, "Rinko is {step}. A change that needs that is not in the program yet."),
                false => writeln!(out, "The program has the code of its last run: Rinko is {step}. Your changes come after that."),
            };
        }
        if self.is_behind {
            out.push_str("The program does not answer. Your last change goes in when the program answers again, or ask `start again`.\n");
        }
        for Mistake { file, line, column, text, kind, .. } in &self.mistakes {
            let place: String = if *line == 0 { String::new() } else { format!("{}:{line}:{column}: ", from_folder(file, folder)) };
            let _ = writeln!(out, "{place}{}{text}", if *kind == MistakeKind::Limit { "Rinko can't run " } else { "" });
        }
        // The mistake of a C library names no function: those that call the library
        // have their new code.
        let keeps_old = |mistake: &&Mistake| mistake.kind == MistakeKind::Waits || mistake.kind == MistakeKind::Limit && mistake.function.is_some();
        let mut others = self.mistakes.iter().filter(keeps_old).peekable();
        if self.is_held {
            out.push_str("Your last change is not in the program: Rinko waits until these mistakes are fixed.\n");
        } else if others.peek().is_some() {
            let has_functions: bool = others.any(|mistake| mistake.function.is_some());
            out.push_str(if has_functions { "A function with a mistake runs with its old code.\n" } else { "The program runs on with its old code.\n" });
        } else if !self.mistakes.is_empty() {
            out.push_str("Your last change is in the program. The program panics where code or a library is missing.\n");
        } else if self.failed.is_none() && self.changes_wait.is_none() {
            out.push_str("No mistakes.\n");
        }
        if let Some(panic) = &self.panic {
            _ = writeln!(out, "{}", told_panic(panic, folder));
        }
        if let Some(why) = &self.failed {
            // A path in it is one of a file in the project, as a rule.
            let in_folder: String = format!("{}{}", folder.display(), std::path::MAIN_SEPARATOR);
            _ = writeln!(out, "Not in the program: {}", why.replace(&in_folder, ""));
        }
        if let Some(what) = &self.fault {
            _ = writeln!(out, "Rinko has a fault: {what}");
        }
        out.truncate(out.trim_end().len());
        out
    }
}

pub fn told_panic(panic: &Panic, folder: &Path) -> String {
    let mut out: String = format!("The program panicked at {}:{}: {}", from_folder(&panic.file, folder), panic.line, panic.message);
    for call in panic.calls.iter().take(6) {
        _ = write!(out, "\n  in {}, {}:{}", call.name, from_folder(&call.file, folder), call.line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The code of before the last save is not taken for the new one.
    #[test]
    fn a_change_that_waits_is_told_of() {
        let mut status = Status { runs: true, changes_wait: Some("reading your app's source".to_string()), ..Status::default() };
        assert_eq!(status.told(Path::new("")), "The program runs. No change since the start.\nThe program has the code of its last run: Rinko is reading your app's source. Your changes come after that.");
        status.hear(&News::ChangesWait(None));
        assert_eq!(status.told(Path::new("")), "The program runs. No change since the start.\nNo mistakes.");
        status.hear(&News::ChangesWait(Some("checking which crates your app uses".into())));
        assert!(status.told(Path::new("")).contains("Rinko is checking which crates your app uses. A change that needs that is not in the program yet."));
    }

    /// Red when a program is said to run that cargo still builds.
    #[test]
    fn a_program_that_cargo_builds_does_not_run_yet() {
        let mut status = Status { runs_as_built: true, ended: Some(Some(3)), ..Status::default() };
        status.hear(&News::Step("building the crates your app uses".to_string()));
        assert_eq!(status.told(Path::new("")), "Cargo builds the program. It runs without hot reload.");
        status.hear(&News::Started { seconds: 1.0 });
        status.runs = true;
        assert_eq!(status.told(Path::new("")), "The program runs without hot reload. Ask `start again` after a change.");
    }

    #[test]
    fn a_fault_in_rinko_is_told_until_the_next_change() {
        let mut status = Status { runs: true, ..Status::default() };
        status.hear(&News::Fault("panicked at round.rs:7: no such piece".to_string()));
        assert!(status.told(Path::new("")).ends_with("\nRinko has a fault: panicked at round.rs:7: no such piece"));
        status.hear(&News::Changed { functions: 1, milliseconds: 20.0 });
        assert!(!status.told(Path::new("")).contains("fault"));
    }

    /// The code that calls a C library is new, also when the library is missing.
    #[test]
    fn code_that_lacks_a_library_is_not_told_of_as_old() {
        for (kind, function, end) in [
            (MistakeKind::Runs, None, "The program panics where code or a library is missing.\n"),
            (MistakeKind::Limit, None, "The program panics where code or a library is missing.\n"),
            (MistakeKind::Limit, Some("app::draw".to_string()), "A function with a mistake runs with its old code.\n"),
        ] {
            let mut status = Status { runs: true, mistakes: vec![Mistake { kind, function, ..Mistake::of_file(Path::new("main.rs"), "text".into()) }], ..Status::default() };
            let told: String = status.told(Path::new(""));
            assert!(told.ends_with(end.trim_end()), "{told}");
        }
    }
}
