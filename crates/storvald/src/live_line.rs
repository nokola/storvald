//! What the line "Run live" in the side pane's tree says at its right: what the
//! project's program does now, in a word or two.

use std::borrow::Cow;

use rinko_talk::BUILDS_THE_CRATES;

use crate::live_run::{Built, LiveRun, Said, Stage};

/// The words, and whether the person has something to do: then they stand out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveLine {
    /// "": the program waits for a press.
    pub words: Cow<'static, str>,
    pub is_warning: bool,
}

impl LiveLine {
    pub fn of(run: &LiveRun) -> LiveLine {
        if run.is_asleep() { LiveLine::default() } else { LiveLine::of_said(&run.said()) }
    }

    /// Crates are built, `built` of them so far.
    pub fn of_build(built: Option<Built>) -> LiveLine {
        match built {
            Some(Built { done, of }) => LiveLine { words: format!("building {done} of {of}").into(), is_warning: false },
            None => says("building"),
        }
    }

    fn of_said(said: &Said) -> LiveLine {
        if said.is_stopped {
            return says("stopped");
        }
        if said.needs_rust {
            return warns("needs Rust");
        }
        match (said.mistakes.len(), &said.stage) {
            (0, Stage::Prepares(_)) if said.trouble.is_some() => warns("can't start"),
            (0, Stage::Prepares(step)) if step == BUILDS_THE_CRATES => LiveLine::of_build(said.built),
            (0, Stage::Prepares(_)) => says("starting"),
            (0, Stage::Runs) => match &said.changes_wait {
                _ if said.is_behind => warns("not responding"),
                _ if said.panic.is_some() => warns("panicked"),
                Some(step) if step == BUILDS_THE_CRATES => LiveLine::of_build(said.built),
                _ => says("running"),
            },
            (0, Stage::Ended(Some(0))) => says("ended"),
            (0, Stage::Ended(Some(code))) => warns(format!("ended with code {code}")),
            (0, Stage::Ended(None)) => warns("crashed"),
            (0, Stage::Over) if said.has_run && said.trouble.is_none() => says("ended"),
            (0, Stage::Over) => warns("couldn't start"),
            (1, _) => warns("1 mistake"),
            (count, _) => warns(format!("{count} mistakes")),
        }
    }
}

fn says(words: &'static str) -> LiveLine {
    LiveLine { words: Cow::Borrowed(words), is_warning: false }
}

fn warns(words: impl Into<Cow<'static, str>>) -> LiveLine {
    LiveLine { words: words.into(), is_warning: true }
}

#[cfg(test)]
mod tests {
    use rinko_talk::{Mistake, MistakeKind, Panic};

    use super::*;

    fn line(said: Said) -> String {
        let LiveLine { words, is_warning } = LiveLine::of_said(&said);
        format!("{words}{}", if is_warning { "!" } else { "" })
    }

    fn at(stage: Stage) -> Said {
        Said { stage, ..Said::default() }
    }

    #[test]
    fn the_line_says_what_the_program_does() {
        let prepares = |step: &str| at(Stage::Prepares(step.to_string()));
        let built = Some(Built { done: 12, of: 287 });
        assert_eq!([line(prepares("")), line(prepares("reading your app's source")), line(prepares(BUILDS_THE_CRATES)), line(Said { built, ..prepares(BUILDS_THE_CRATES) })], ["starting", "starting", "building", "building 12 of 287"]);
        assert_eq!([Stage::Runs, Stage::Ended(Some(0)), Stage::Ended(Some(3)), Stage::Ended(None), Stage::Over].map(|stage| line(at(stage))), ["running", "ended", "ended with code 3!", "crashed!", "couldn't start!"]);
        assert_eq!(line(Said { has_run: true, ..at(Stage::Over) }), "ended");
        assert_eq!(line(Said { is_stopped: true, ..at(Stage::Ended(None)) }), "stopped", "the person did that");
        // It runs, and its crates are built for the next change.
        assert_eq!(line(Said { changes_wait: Some(BUILDS_THE_CRATES.to_string()), built, ..at(Stage::Runs) }), "building 12 of 287");
    }

    #[test]
    fn what_the_person_has_to_do_stands_out() {
        let mistake = Mistake { file: "src/main.rs".into(), line: 2, column: 5, text: "expected `u32`".to_string(), function: None, kind: MistakeKind::Waits };
        assert_eq!(line(Said { mistakes: vec![mistake.clone()], ..at(Stage::Runs) }), "1 mistake!");
        assert_eq!(line(Said { mistakes: vec![mistake.clone(), mistake], ..at(Stage::Prepares(String::new())) }), "2 mistakes!");
        let panic = Some(Panic { message: "no star".to_string(), file: "src/sky.rs".into(), line: 9, calls: Vec::new() });
        assert_eq!(line(Said { panic, ..at(Stage::Runs) }), "panicked!");
        assert_eq!([line(Said { needs_rust: true, ..Said::default() }), line(Said { is_behind: true, ..at(Stage::Runs) })], ["needs Rust!", "not responding!"]);
        assert_eq!(line(Said { trouble: Some("no `Cargo.toml`".to_string()), ..Said::default() }), "can't start!");
    }
}
