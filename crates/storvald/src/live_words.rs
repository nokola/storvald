//! What the pane of a program that runs live says of it, and where: what the
//! person has to know in a box in the middle, with how to run it. While it
//! runs: what a saved change waits for in the line under the tools, and a
//! button to run it again over the program's lower edge. The rest stands
//! beside the tools.

use rinko_talk::{BUILDS_SCRIPTS, BUILDS_THE_CRATES, READS_LEFT_OUT};
use turbodot::inside::{AnotherVersion, GuestPlace};

use crate::live_run::{Built, Said, Stage, step_in_words};

/// Whether a save changes the program while it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotReload {
    On,
    /// The program couldn't start with it, and may without
    /// (`LiveRun::may_start_without_reload`).
    Fails,
    Off,
}

/// What a run says now. "": nothing shows there.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// The program is not there yet, or no more.
    pub title: String,
    /// Nothing of the program runs: under the title stands how to run it.
    pub can_run: bool,
    /// Under that: why, or what helps.
    pub note: &'static str,
    /// What Rinko is at while it gets the program ready.
    pub step: String,
    /// The program runs without the last change: what that waits for, and why.
    /// Stands in the line under the tools.
    pub waits: String,
    /// It runs without the last change until the person runs it again: what the
    /// button for that says.
    pub again: String,
    /// Beside the tools: nobody has to read it.
    pub aside: String,
}

impl Words {
    /// Of a program that nobody has run yet.
    pub fn before_first_run(hot_reload: HotReload) -> Words {
        Words::with_run("", if hot_reload == HotReload::Off { "" } else { "Change source code to update your app live on save." })
    }

    /// Of a project with several programs of which the person has picked none.
    pub fn before_pick() -> Words {
        Words::with_run("Which program do you want to run?", "")
    }

    pub fn of(said: &Said, place: Option<GuestPlace>, hot_reload: HotReload) -> Words {
        let is_off: bool = hot_reload == HotReload::Off;
        if said.is_stopped {
            return Words::with_run("App stopped", "");
        }
        if said.needs_rust {
            return Words::in_middle("Waiting for you to install Rust", "");
        }
        match &said.stage {
            Stage::Prepares(_) if hot_reload == HotReload::Fails => Words::in_middle("App couldn't start with hot reload", "App will start once you fix this."),
            Stage::Over if hot_reload == HotReload::Fails => Words::with_run("App couldn't start with hot reload", ""),
            Stage::Prepares(_) if said.trouble.is_some() || (said.is_held && !said.mistakes.is_empty()) => Words::in_middle("App will start once you fix this", ""),
            Stage::Prepares(step) if step.is_empty() => Words::in_middle("Starting your app…", ""),
            Stage::Prepares(step) => Words { step: step_in_words(step), ..Words::in_middle("Starting your app…", if is_off { "First start can take a minute or more." } else { "First start can take a minute or more. Afterwards, hot reload is instant." }) },
            Stage::Runs if is_off => Words { again: if said.is_outdated { "Code changed. Run again to see your changes".to_string() } else { String::new() }, aside: how_it_runs(said, place), ..Words::default() },
            Stage::Runs => {
                let waits: String = what_waits(said);
                // One at a time: together they would say that changes show in a
                // moment, and that only a new run shows them.
                let again: String = if waits.is_empty() { shows_when_run_again(said) } else { String::new() };
                Words { waits, again, aside: how_it_runs(said, place), ..Words::default() }
            }
            Stage::Ended(code) => {
                let title: String = match code {
                    Some(0) => "App ended".to_string(),
                    Some(code) => format!("App ended with code {code}"),
                    None => "App crashed".to_string(),
                };
                Words::with_run(title, if is_off { "" } else { "Saving a change runs your app too." })
            }
            Stage::Over if is_off && !said.mistakes.is_empty() => Words::with_run("App couldn't start", "Fix the mistakes first."),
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

    /// What the box in the middle would say, as one line: for a program with no
    /// window, whose output takes the room where the box would be. Without
    /// `waits` and `aside`: their places are there for such a program too.
    pub fn as_line(&self) -> String {
        match (self.title.as_str(), self.note) {
            ("", _) => String::new(),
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

/// What to do about an app Storvald can't show: it was built with another
/// TurboDot (`LiveRun::another_version`). `of_storvald`, `of_app`: the versions
/// of TurboDot the two build with; `None`: the app's is not known.
///
/// Needed in two wordings: an app with an older TurboDot is the app's to
/// update, one with a newer TurboDot is Storvald's.
pub fn of_another_turbodot(version: AnotherVersion, of_storvald: &str, of_app: Option<&str>) -> String {
    match (version, of_app.filter(|of_app| *of_app != of_storvald)) {
        (AnotherVersion::Older, _) => format!("App opened in separate window because its `turbodot` dependency in `Cargo.toml` needs update to {of_storvald}."),
        (AnotherVersion::Newer, Some(of_app)) => format!("App opened in separate window. Storvald uses TurboDot {of_storvald} and app uses {of_app}. Update Storvald to latest version to pick up TurboDot {of_app}."),
        (AnotherVersion::Newer, None) => format!("App opened in separate window. Storvald uses TurboDot {of_storvald} and app uses a newer one. Update Storvald to latest version."),
    }
}

/// Why a saved change is not in the running program yet. Empty: nothing waits.
///
/// Needed because the program runs on with its older code meanwhile: without
/// the reason a person reads "Changes will show in a moment" and can't tell
/// what the moment is for.
///
/// Rinko names what it is at (`Said::changes_wait`): "reading your app's
/// source" right after a start from the build of last time, `READS_LEFT_OUT`
/// for a change that reaches a crate Rinko left out, and cargo's steps after
/// a change of the project's crates.
fn what_waits(said: &Said) -> String {
    const SHOWS_SOON: &str = "Changes will show in a moment";
    match &said.changes_wait {
        _ if said.is_behind => "App not responding. Changes paused until app responds".to_string(),
        Some(_) if let Some(crates) = listed(&said.goes_live) => format!("App will restart once. Afterwards changes in {crates} show without restart"),
        Some(step) if step == BUILDS_THE_CRATES => step_in_words(step),
        Some(step) if step == BUILDS_SCRIPTS => format!("`build.rs` updated. {SHOWS_SOON}"),
        Some(step) if step == READS_LEFT_OUT => format!("Reading crates. {SHOWS_SOON}"),
        Some(step) if step.is_empty() => SHOWS_SOON.to_string(),
        Some(step) => format!("{}. {SHOWS_SOON}", step_in_words(step).trim_end_matches('…')),
        None => String::new(),
    }
}

fn shows_when_run_again(said: &Said) -> String {
    listed(&said.shows_at_next_start).map(|names| format!("{names} changed. Run again to see your changes")).unwrap_or_default()
}

/// "`main`, `Game::new` and `first`". `None`: there is none.
pub fn listed(names: &[String]) -> Option<String> {
    /// A type that many others hold changes them all.
    const NAMED: usize = 3;
    let mut parts: Vec<String> = names.iter().take(NAMED).map(|name| format!("`{name}`")).collect();
    if names.len() > NAMED {
        parts.push(format!("{} more", names.len() - NAMED));
    }
    match parts.split_last()? {
        (only, []) => Some(only.clone()),
        (last, others) => Some(format!("{} and {last}", others.join(", "))),
    }
}

/// What the line under the pane's tools says of hot reload, where the switch
/// beside the tools does not tell it. Empty where the switch does.
///
/// Needed in two cases. The switch is off, and a saved `.gogo` file shows in
/// the app all the same: its pages follow their files, which only the app
/// knows. And the app is in a window of its own, away from the switch: the
/// person there does not see which saves show.
///
/// `has_hot_reload`: the side of the switch. `is_following_page_files`: the app
/// that runs said so (`Guest::is_following_page_files`). `is_in_own_window`:
/// the app that runs is in a window of its own.
pub fn hot_reload_note(has_hot_reload: bool, is_following_page_files: bool, is_in_own_window: bool) -> &'static str {
    match (is_in_own_window, has_hot_reload, is_following_page_files) {
        (true, true, _) => "Own window: Hot reloading for Gogo UI and code",
        (true, false, true) => "Own window: Hot reloading for Gogo UI only",
        (false, false, true) => "Hot reloading for Gogo UI only",
        // As the switch says: on in the pane, or off.
        (false, true, _) | (_, false, false) => "",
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
    use rinko_talk::{Mistake, MistakeKind};

    use super::*;
    use crate::live_run::StartedAgain;

    fn middle(said: Said) -> [String; 2] {
        let Words { title, step, waits, aside, .. } = Words::of(&said, None, HotReload::On);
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
        assert!(!Words::of(&at(Stage::Prepares(String::new())), None, HotReload::On).can_run);
        let titles = [Stage::Ended(Some(0)), Stage::Ended(Some(3)), Stage::Ended(None), Stage::Over].map(|stage| {
            let words = Words::of(&at(stage), None, HotReload::On);
            assert!(words.can_run, "{words:?}");
            words.title
        });
        assert_eq!(titles, ["App ended", "App ended with code 3", "App crashed", "App couldn't start"]);
    }

    /// Red when what a change waits for hides beside the tools again, or no
    /// longer says why it waits.
    #[test]
    fn what_a_change_waits_for_says_why_and_stands_apart() {
        let waits = |said: Said| {
            let words = Words::of(&said, None, HotReload::On);
            assert_eq!((words.title.as_str(), words.aside.as_str()), ("", "App is running"));
            words.waits
        };
        let step = |step: &str| Said { changes_wait: Some(step.to_string()), ..at(Stage::Runs) };
        assert_eq!([waits(at(Stage::Runs)), waits(step("reading your app's source")), waits(step(BUILDS_THE_CRATES))], ["", "Reading your app's source. Changes will show in a moment", "Building the crates your app uses…"]);
        assert_eq!([waits(step(READS_LEFT_OUT)), waits(step("checking which crates your app uses")), waits(step(""))], ["Reading crates. Changes will show in a moment", "Checking which crates your app uses. Changes will show in a moment", "Changes will show in a moment"]);
        assert_eq!(waits(step(BUILDS_SCRIPTS)), "`build.rs` updated. Changes will show in a moment");
        assert_eq!(waits(Said { goes_live: vec!["gogo-ui".to_string()], ..step(BUILDS_THE_CRATES) }), "App will restart once. Afterwards changes in `gogo-ui` show without restart");
        assert_eq!(waits(Said { is_behind: true, ..step(BUILDS_THE_CRATES) }), "App not responding. Changes paused until app responds");
    }

    #[test]
    fn how_long_a_change_took_stands_beside_the_tools() {
        let aside = |change_ms: Option<f32>, is_new: bool| {
            let started_again = is_new.then(|| StartedAgain { changed: Vec::new(), why: String::new() });
            Words::of(&Said { change_ms, started_again, ..at(Stage::Runs) }, None, HotReload::On).aside
        };
        assert_eq!([aside(Some(12.4), false), aside(Some(1240.0), false), aside(Some(80.0), true), aside(None, true)], ["App updated in 12 ms", "App updated in 1.2 s", "App restarted in 80 ms", "App restarted"]);
        assert_eq!(Words::of(&at(Stage::Runs), Some(GuestPlace::Waiting), HotReload::On).aside, "App is restarting…");
    }

    /// Red when the pane promises that a save does something, or blames hot reload
    /// for what cargo refuses too.
    #[test]
    fn a_program_without_hot_reload_waits_for_a_press() {
        let words = |said: Said| {
            let words = Words::of(&said, Some(GuestPlace::Inside), HotReload::Off);
            [words.title, words.note.to_string(), words.waits, words.aside]
        };
        assert_eq!(words(at(Stage::Runs)), ["", "", "", "App is running"]);
        // In the pane the switch says it, but for pages that follow their files with it off.
        assert_eq!([(true, true), (true, false), (false, true), (false, false)].map(|(has_hot_reload, is_following)| hot_reload_note(has_hot_reload, is_following, false)), ["", "", "Hot reloading for Gogo UI only", ""]);
        assert_eq!([(true, true), (true, false), (false, true), (false, false)].map(|(has_hot_reload, is_following)| hot_reload_note(has_hot_reload, is_following, true)), ["Own window: Hot reloading for Gogo UI and code", "Own window: Hot reloading for Gogo UI and code", "Own window: Hot reloading for Gogo UI only", ""]);
        assert_eq!([false, true].map(|is_outdated| Words::of(&Said { is_outdated, ..at(Stage::Runs) }, None, HotReload::Off).again), ["", "Code changed. Run again to see your changes"]);
        assert_eq!([HotReload::On, HotReload::Off].map(|way| Words::before_first_run(way).note), ["Change source code to update your app live on save.", ""]);
        assert_eq!(words(at(Stage::Ended(Some(3))))[..2], ["App ended with code 3", ""]);
        assert!(!words(at(Stage::Prepares(BUILDS_THE_CRATES.to_string())))[1].contains("hot reload"));
        let mistake = Mistake { file: "src/main.rs".into(), line: 2, column: 5, text: "mismatched types".to_string(), function: None, kind: MistakeKind::Waits };
        assert_eq!(words(Said { mistakes: vec![mistake], has_run: true, ..at(Stage::Over) })[..2], ["App couldn't start", "Fix the mistakes first."]);
        assert_eq!(Words::of(&at(Stage::Over), None, HotReload::Fails).title, "App couldn't start with hot reload");
    }

    #[test]
    fn a_change_that_only_a_new_run_shows_is_named() {
        let with = |names: &[&str], changes_wait: Option<&str>| Words::of(&Said { shows_at_next_start: names.iter().map(ToString::to_string).collect(), changes_wait: changes_wait.map(str::to_string), ..at(Stage::Runs) }, None, HotReload::On);
        assert_eq!(with(&["main"], None).again, "`main` changed. Run again to see your changes");
        assert_eq!(with(&["a", "b", "c", "d"], None).again, "`a`, `b`, `c` and 1 more changed. Run again to see your changes");
        assert_eq!(with(&[], None).again, "");
        let Words { waits, again, .. } = with(&["main"], Some("reading your app's source"));
        assert_eq!((waits.as_str(), again.as_str()), ("Reading your app's source. Changes will show in a moment", ""), "one at a time");
    }

    /// Red when an app with a newer TurboDot is told to change its own
    /// `Cargo.toml`: what helps there is a newer Storvald.
    #[test]
    fn an_app_of_another_turbodot_hears_which_of_the_two_to_update() {
        assert_eq!(of_another_turbodot(AnotherVersion::Older, "0.8.0", Some("0.7.3")), "App opened in separate window because its `turbodot` dependency in `Cargo.toml` needs update to 0.8.0.");
        assert_eq!(of_another_turbodot(AnotherVersion::Newer, "0.7.3", Some("0.8.0")), "App opened in separate window. Storvald uses TurboDot 0.7.3 and app uses 0.8.0. Update Storvald to latest version to pick up TurboDot 0.8.0.");
        let unknown: &str = "App opened in separate window. Storvald uses TurboDot 0.7.3 and app uses a newer one. Update Storvald to latest version.";
        assert_eq!([of_another_turbodot(AnotherVersion::Newer, "0.7.3", None), of_another_turbodot(AnotherVersion::Newer, "0.7.3", Some("0.7.3"))], [unknown, unknown], "the same number says nothing");
    }

    #[test]
    fn a_program_with_no_window_says_it_in_one_line() {
        assert_eq!(Words::of(&at(Stage::Ended(Some(3))), None, HotReload::On).as_line(), "App ended with code 3. Saving a change runs your app too.");
        assert_eq!(Words::of(&at(Stage::Over), None, HotReload::On).as_line(), "App couldn't start");
        assert_eq!(Words::of(&at(Stage::Runs), None, HotReload::On).as_line(), "");
        // The line under the tools says it, for a program with no window too.
        assert_eq!(Words::of(&Said { changes_wait: Some("reading your app's source".to_string()), ..at(Stage::Runs) }, None, HotReload::On).as_line(), "");
    }
}
