//! What the pane of a program that runs live says of it, and where: what the
//! person has to know in a box in the middle, with the button that runs it, or
//! over the program's lower edge while it runs. The rest stands beside the tools.

use rinko_talk::BUILDS_THE_CRATES;
use turbodot::inside::GuestPlace;

use crate::live_run::{Built, Said, Stage, step_in_words};

/// What a run says now. "": nothing shows there.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// The program is not there yet, or no more.
    pub title: String,
    /// Nothing of the program runs: "Run" stands under the title.
    pub can_run: bool,
    /// Under that: why, or what helps.
    pub note: &'static str,
    /// What Rinko is at while it gets the program ready.
    pub step: String,
    /// The program runs without the last change: what that waits for.
    pub waits: String,
    /// Beside the tools: nobody has to read it.
    pub aside: String,
}

impl Words {
    /// Of a program that nobody has run yet.
    pub fn before_first_run() -> Words {
        Words::with_run("", "Each save updates your app.")
    }

    pub fn of(said: &Said, place: Option<GuestPlace>) -> Words {
        if said.is_stopped {
            return Words::with_run("App stopped", "");
        }
        if said.needs_rust {
            return Words::in_middle("Waiting for you to install Rust", "");
        }
        match &said.stage {
            Stage::Prepares(_) if said.trouble.is_some() || (said.is_held && !said.mistakes.is_empty()) => Words::in_middle("App will start once you fix this", ""),
            Stage::Prepares(step) if step.is_empty() => Words::in_middle("Starting your app…", ""),
            Stage::Prepares(step) => Words { step: step_in_words(step), ..Words::in_middle("Starting your app…", "First start can take a minute or more. Afterwards, hot reload is instant.") },
            Stage::Runs => Words { waits: what_waits(said), aside: how_it_runs(said, place), ..Words::default() },
            Stage::Ended(code) => {
                let title: String = match code {
                    Some(0) => "App ended".to_string(),
                    Some(code) => format!("App ended with code {code}"),
                    None => "App crashed".to_string(),
                };
                Words::with_run(title, "Saving a change runs your app too.")
            }
            Stage::Over if said.has_run => Words::with_run("App ended", ""),
            Stage::Over => Words::with_run("App couldn't start", ""),
        }
    }

    fn with_run(title: impl Into<String>, note: &'static str) -> Words {
        Words { can_run: true, ..Words::in_middle(title, note) }
    }

    fn in_middle(title: impl Into<String>, note: &'static str) -> Words {
        Words { title: title.into(), note, ..Words::default() }
    }

    /// All of it but `aside`, as one line: for a program with no window, whose
    /// output takes the room where the box would be.
    pub fn as_line(&self) -> String {
        match (self.title.as_str(), self.note) {
            ("", _) => self.waits.clone(),
            (title, "") => title.to_string(),
            (title, note) => format!("{title}. {note}"),
        }
    }
}

/// How far the crates of a program are that nobody has run yet
/// (`quiet_build`). `built`: so many of them are there.
pub fn built_ahead(built: Option<Built>) -> String {
    const BUILDS: &str = "Building in the background";
    built.map_or_else(|| BUILDS.to_string(), |Built { done, of }| format!("{BUILDS}: {done} of {of}"))
}

fn what_waits(said: &Said) -> String {
    match &said.changes_wait {
        _ if said.is_behind => "App is not responding. Changes will show once app responds".to_string(),
        Some(step) if step == BUILDS_THE_CRATES => step_in_words(step),
        Some(_) => "Your changes will show in a moment".to_string(),
        None => String::new(),
    }
}

fn how_it_runs(said: &Said, place: Option<GuestPlace>) -> String {
    let (is_new, was): (bool, &str) = if said.started_again.is_some() { (true, "App restarted") } else { (false, "App updated") };
    match said.change_ms {
        _ if place == Some(GuestPlace::Waiting) => "App is restarting…".to_string(),
        Some(ms) if ms < 1000.0 => format!("{was} in {ms:.0} ms"),
        Some(ms) => format!("{was} in {:.1} s", ms / 1000.0),
        None if is_new => was.to_string(),
        None => "App is running".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_run::StartedAgain;

    fn middle(said: Said) -> [String; 2] {
        let Words { title, step, waits, aside, .. } = Words::of(&said, None);
        assert_eq!([waits, aside], [String::new(), String::new()], "nothing beside it");
        [title, step]
    }

    fn at(stage: Stage) -> Said {
        Said { stage, ..Said::default() }
    }

    #[test]
    fn a_start_and_an_end_stand_in_the_middle() {
        let prepares = |step: &str| middle(at(Stage::Prepares(step.to_string())));
        assert_eq!(prepares(""), ["Starting your app…", ""]);
        assert_eq!(prepares("reading your app's source"), ["Starting your app…", "Reading your app's source…"]);
        assert_eq!(prepares(BUILDS_THE_CRATES), ["Starting your app…", "Building the crates your app uses…"]);
        assert_eq!(middle(Said { trouble: Some("no `Cargo.toml`".to_string()), ..at(Stage::Prepares("reading".to_string())) }), ["App will start once you fix this", ""]);
        assert_eq!(middle(Said { needs_rust: true, ..Said::default() }), ["Waiting for you to install Rust", ""]);
        assert_eq!(middle(Said { is_stopped: true, ..at(Stage::Runs) }), ["App stopped", ""]);
        assert!(!Words::of(&at(Stage::Prepares(String::new())), None).can_run);
        let titles = [Stage::Ended(Some(0)), Stage::Ended(Some(3)), Stage::Ended(None), Stage::Over].map(|stage| {
            let words = Words::of(&at(stage), None);
            assert!(words.can_run, "{words:?}");
            words.title
        });
        assert_eq!(titles, ["App ended", "App ended with code 3", "App crashed", "App couldn't start"]);
    }

    /// Red when what a change waits for hides beside the tools again.
    #[test]
    fn what_a_change_waits_for_stands_over_the_program() {
        let waits = |said: Said| {
            let words = Words::of(&said, None);
            assert_eq!((words.title.as_str(), words.aside.as_str()), ("", "App is running"));
            words.waits
        };
        let step = |step: &str| Said { changes_wait: Some(step.to_string()), ..at(Stage::Runs) };
        assert_eq!([waits(at(Stage::Runs)), waits(step("reading your app's source")), waits(step(BUILDS_THE_CRATES))], ["", "Your changes will show in a moment", "Building the crates your app uses…"]);
        assert_eq!(waits(Said { is_behind: true, ..step(BUILDS_THE_CRATES) }), "App is not responding. Changes will show once app responds");
    }

    #[test]
    fn how_long_a_change_took_stands_beside_the_tools() {
        let aside = |change_ms: Option<f32>, is_new: bool| {
            let started_again = is_new.then(|| StartedAgain { changed: Vec::new(), why: String::new() });
            Words::of(&Said { change_ms, started_again, ..at(Stage::Runs) }, None).aside
        };
        assert_eq!([aside(Some(12.4), false), aside(Some(1240.0), false), aside(Some(80.0), true), aside(None, true)], ["App updated in 12 ms", "App updated in 1.2 s", "App restarted in 80 ms", "App restarted"]);
        assert_eq!(Words::of(&at(Stage::Runs), Some(GuestPlace::Waiting)).aside, "App is restarting…");
    }

    #[test]
    fn a_program_with_no_window_says_it_in_one_line() {
        assert_eq!(Words::of(&at(Stage::Ended(Some(3))), None).as_line(), "App ended with code 3. Saving a change runs your app too.");
        assert_eq!(Words::of(&at(Stage::Over), None).as_line(), "App couldn't start");
        assert_eq!(Words::of(&at(Stage::Runs), None).as_line(), "");
    }
}
