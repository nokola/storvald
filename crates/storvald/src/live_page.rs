//! A project's program while it runs live, as its pane of the project's page
//! shows it. Picture: `ui/live_page.gogo`; the program and what is known of it
//! are `live_run`'s.
//!
//! The program is as good here as in a window of its own: it draws every
//! picture itself, in the size of its box, and hears the mouse, the fingers, a
//! pen and every key (`turbodot::inside`). "Own window" gives it one, and it
//! goes on there as it is.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;

use turbodot::gogo::prop::{Halign, Sizing, Valign};
use turbodot::gogo::runtime::DISABLED;
use turbodot::inside::GuestPlace;
use turbodot::prelude::*;

use crate::AppState;
use crate::ai_files::path_text;
use crate::end_in_view::EndInView;
use crate::live_run::{BUILDS_THE_CRATES, Built, GETS_RINKO, LiveRun, Said, Stage, StartedAgain, step_in_words};
use crate::live_tests_page::LiveTestsPage;
use crate::needed::{self, Missing, Needed};
use crate::pane_kind::LIVE_PATH;
use crate::project_files::key_of;
use crate::project_page::ProjectPage;
use crate::screen_size::{fit_in, picks_are_settings, screen_of};
use crate::settings::{LiveLook, PreviewSize};
use crate::ui::live_page::{Handler, NAMES, Orientation, PAGE, Size};

/// How high the output is until the person drags its bar.
const OUTPUT_HEIGHT_EPX: u32 = 160;

/// How thick the line around a screen picked is.
const EDGE: Epx = Epx(1.0);

/// What to do about a program Storvald can't show. Storvald and TurboDot come
/// out together, with one number.
const OF_ANOTHER_VERSION: &str = concat!("Your app opened in its own window, because your app and Storvald use different TurboDot versions. To see your app here, set `turbodot` to ", env!("CARGO_PKG_VERSION"), " in your app's Cargo.toml.");

/// A line break inside a Markdown paragraph: two spaces at a line's end.
const HARD_BREAK: &str = "  \n";

/// What the address of a link of the mistakes begins with, before its place in
/// `LivePage::places`.
pub const PLACE: &str = "place:";

picks_are_settings!(Size, Orientation);

/// What the page shows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// `Said::version`.
    version: u64,
    /// The person has not started it since Storvald did (`LiveRun::is_asleep`).
    is_asleep: bool,
    place: Option<GuestPlace>,
    /// The program has no window: what it prints takes all the room.
    is_console: bool,
    /// The program can't be shown here (`LiveRun::is_of_another_version`).
    is_of_another_version: bool,
    picks: LiveLook,
    missing: Missing,
}

/// The page of a program that runs live.
pub struct LivePage {
    run: Rc<RefCell<LiveRun>>,
    look: Option<Look>,
    /// Where each link of the mistakes leads: a file as the project's page
    /// names it, and a line, 0 for the file alone.
    places: Vec<(String, u32)>,
    output_end: EndInView,
    log_end: EndInView,
    /// The output has other words since the last frame, or another height: its
    /// end is brought into view once it is laid out.
    is_output_new: bool,
    /// The program has just begun, and it is not known yet whether it has a
    /// window.
    waits_for_window: bool,
    /// It takes the keyboard once it is laid out.
    is_keyboard_due: bool,
}

impl LivePage {
    /// The page of `run`. `is_keyboard_due`: the person opened it, and uses the
    /// program next.
    pub fn new(run: Rc<RefCell<LiveRun>>, is_keyboard_due: bool) -> LivePage {
        LivePage { run, look: None, places: Vec::new(), output_end: EndInView::default(), log_end: EndInView::default(), is_output_new: false, waits_for_window: false, is_keyboard_due }
    }

    /// Gives the program the keyboard: its pane was picked.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        host.focus(NAMES.app);
    }

    /// Opens a file of the project beside the program. `path`: as the project's
    /// page names it; `line`: 0 for the file alone.
    pub fn go_to(&mut self, host: &mut Host<AppState>, path: String, line: u32) {
        host.with_parent_page(|project: &mut ProjectPage, host| project.go_beside(host, LIVE_PATH, path, (line > 0).then(|| line.into())));
    }

    /// Has the project's tests run and show, or no more.
    fn show_tests(&self, host: &mut Host<AppState>, is_on: bool) {
        self.run.borrow_mut().run_tests(is_on);
        if is_on {
            host.nav.set_child_page(NAMES.tests_page, LiveTestsPage::new(self.run.clone()));
        } else {
            host.nav.remove_child_page(NAMES.tests_page);
        }
    }

    /// Shows what is new in the run.
    fn follow(&mut self, host: &mut Host<AppState>) {
        let run = self.run.borrow();
        let may_show_itself: bool = run.may_show_itself();
        let said = run.said();
        // One that has just started again, or was stopped, is what it was
        // before.
        let was_console: bool = self.look.is_some_and(|look| look.is_console);
        let is_undecided: bool = run.place().is_none() || may_show_itself;
        let is_ready: bool = !matches!(said.stage, Stage::Prepares(_));
        let is_of_another_version: bool = run.is_of_another_version();
        // One that never ran has nothing to show: `trouble` says why.
        let has_output: bool = said.has_run || said.trouble.is_none() || said.lines.iter().any(|line| !line.is_empty());
        let is_console: bool = is_ready && has_output && !run.has_shown_itself() && !is_of_another_version && (was_console || !is_undecided);
        self.waits_for_window = may_show_itself && !is_console && !is_of_another_version;
        let look: Look = Look { version: said.version, is_asleep: run.is_asleep(), place: run.place(), is_console, is_of_another_version, picks: host.app.settings.live, missing: host.app.missing };
        let is_news: bool = self.look != Some(look);
        if is_news {
            self.look = Some(look);
            self.is_output_new = true;
            self.places.clear();
            let mistakes: String = mistakes_in_markdown(&said, &run.on_disk, |file| file.is_file(), &mut self.places);
            // Only when they are others: what is selected in them stays.
            if host.ui.source_of(NAMES.mistakes) != Some(&mistakes) {
                host.ui.set_markdown(NAMES.mistakes, &mistakes);
            }
            host.ui.set_visible(NAMES.mistakes, !mistakes.is_empty());
            let trouble: String = said.trouble.as_deref().map(escaped).unwrap_or_default();
            if host.ui.source_of(NAMES.trouble) != Some(&trouble) {
                host.ui.set_markdown(NAMES.trouble, &trouble);
            }
            host.ui.set_visible(NAMES.trouble, !trouble.is_empty());
            if said.needs_rust && !said.is_stopped {
                needed::show_line(host, NAMES.needed, &[Needed::Rust]);
            } else {
                host.ui.set_visible(NAMES.needed.root, false);
            }
            show(host, &said, &look);
        }
        self.output_end.keep_of_new_text(host.ui, NAMES.printed, is_news);
        self.log_end.keep_of_new_text(host.ui, NAMES.build_log, is_news);
    }

    /// Gives the program the size picked: that of its room, or a screen's. A
    /// screen is drawn as many pixels large as it takes here, so the program
    /// draws each of them itself and nothing is blurred.
    fn size_app(&self, host: &mut Host<AppState>) {
        let LiveLook { size, orientation, .. } = host.app.settings.live;
        let Some(room) = host.ui.layout().map(|layout| layout.rect(NAMES.room)).filter(|room| room.w > Epx::ZERO && room.h > Epx::ZERO) else { return };
        let px_per_epx: PxPerEpx = host.device.screen().px_per_epx;
        let on_screen: Option<(WholeSizePx, PxPerEpx)> = screen_of(size, orientation).map(|screen| {
            let inside_edge: SizeEpx = SizeEpx { w: room.w - EDGE * 2.0, h: room.h - EDGE * 2.0 };
            let of_screen: PxPerEpx = PxPerEpx(px_per_epx.0 * fit_in(inside_edge, screen));
            let px = |side: Epx| (side.0 * of_screen.0).round() as u32;
            (WholeSizePx::new(px(screen.w), px(screen.h)).at_least_one(), of_screen)
        });
        let rt = &mut host.ui.runtime;
        match on_screen {
            None => {
                rt.set_prop(NAMES.app, prop::WIDTH, Sizing::Fill(1.0));
                rt.set_prop(NAMES.app, prop::HEIGHT, Sizing::Fill(1.0));
            }
            Some((size, _)) => {
                let [w, h]: [Epx; 2] = [size.w, size.h].map(|side| Epx(side as f32 / px_per_epx.0));
                rt.set_prop(NAMES.app, prop::WIDTH, Sizing::Exact(w));
                rt.set_prop(NAMES.app, prop::HEIGHT, Sizing::Exact(h));
                rt.set_prop(NAMES.edge, prop::WIDTH, Sizing::Exact(w + EDGE * 2.0));
                rt.set_prop(NAMES.edge, prop::HEIGHT, Sizing::Exact(h + EDGE * 2.0));
            }
        }
        self.run.borrow_mut().app.set_guest_size(on_screen);
    }

    /// Keeps a pick of the tools, made by `change`, for the next run too. A
    /// settings file that cannot be written keeps it for this run of Storvald
    /// alone.
    fn keep_pick(host: &mut Host<AppState>, change: impl FnOnce(&mut LiveLook)) {
        let mut picks: LiveLook = host.app.settings.live;
        change(&mut picks);
        let _ = host.app.set_live_look(picks);
    }
}

/// Shows how far the run is, what can be done with it, and what it printed.
fn show(host: &mut Host<AppState>, said: &Said, look: &Look) {
    let Look { is_asleep, place, is_console, is_of_another_version, picks, .. } = *look;
    let is_in_own_window: bool = place == Some(GuestPlace::InOwnWindow);
    let runs: bool = said.stage == Stage::Runs && !said.is_stopped;
    let is_prepared: bool = matches!(said.stage, Stage::Prepares(_)) && !said.is_stopped && !is_asleep;

    host.ui.set_text(NAMES.now, &if is_asleep { String::new() } else { now_in_words(said, place) });
    host.ui.set_text(NAMES.start_again, if is_asleep { "Run live" } else { "Start again" });
    host.ui.set_text(NAMES.own_window, if is_in_own_window { "Bring back" } else { "Own window" });
    let off: [(NodeId, bool); 5] = [
        (NAMES.own_window, !runs || !matches!(place, Some(GuestPlace::Inside | GuestPlace::InOwnWindow))),
        (NAMES.start_again, is_prepared),
        (NAMES.stop, !runs && !is_prepared),
        // It shows whatever the button says.
        (NAMES.output, is_console || is_asleep),
        (NAMES.tests, is_asleep),
    ];
    let of_screen = NAMES.orientation.radios().iter().map(|radio| (*radio, picks.size == PreviewSize::Fill));
    for (node, is_off) in off.into_iter().chain(of_screen) {
        host.ui.runtime.set_state(node, DISABLED, is_off);
    }
    host.ui.runtime.pick(NAMES.size, Size::from(picks.size));
    host.ui.runtime.pick(NAMES.orientation, Orientation::from(picks.orientation));
    host.ui.set_checked(NAMES.output, picks.shows_output);

    let why_again: String = said.started_again.as_ref().filter(|_| runs).map(start_in_markdown).unwrap_or_default();
    if host.ui.source_of(NAMES.why_again) != Some(&why_again) {
        host.ui.set_markdown(NAMES.why_again, &why_again);
    }
    host.ui.set_visible(NAMES.why_again, !why_again.is_empty());
    host.ui.set_visible(NAMES.held, said.is_held && runs && !said.mistakes.is_empty());
    host.ui.set_visible(NAMES.room, !is_console);
    host.ui.set_visible(NAMES.app, !is_in_own_window);
    host.ui.set_visible(NAMES.edge, picks.size != PreviewSize::Fill && place.is_some() && !is_in_own_window);
    // Its last picture, once it has ended: nothing in it answers.
    host.ui.runtime.set_prop(NAMES.app, prop::OPACITY, if runs { 1.0 } else { 0.4 });
    let note: &str = match &said.stage {
        _ if is_asleep => "Press Run live to run your app here. Each save updates your app.",
        _ if is_in_own_window => "The app is in its own window.",
        Stage::Runs if is_of_another_version && runs => OF_ANOTHER_VERSION,
        _ => "",
    };
    host.ui.set_text(NAMES.note, note);
    host.ui.set_visible(NAMES.note, !note.is_empty());
    show_start(host, said, is_prepared && !is_in_own_window);

    show_lines(host, NAMES.printed, &said.lines);
    let shows_printed: bool = (is_console || picks.shows_output) && !is_asleep;
    let shows_tests: bool = picks.shows_tests && !is_asleep;
    host.ui.set_checked(NAMES.tests, picks.shows_tests);
    for (node, shows) in [(NAMES.printed, shows_printed), (NAMES.tests_edge, shows_printed && shows_tests), (NAMES.tests_page.node(), shows_tests), (NAMES.under, shows_printed || shows_tests)] {
        host.ui.set_visible(node, shows);
    }
    let height: Sizing = if is_console { Sizing::Fill(1.0) } else { Sizing::Exact(Epx(picks.output_height.unwrap_or(OUTPUT_HEIGHT_EPX) as f32)) };
    host.ui.runtime.set_prop(NAMES.under, prop::HEIGHT, height);
}

/// Shows how far the first start is, over what cargo writes meanwhile.
///
/// A program that ran before runs again at once, with no step told: this does
/// not flash by.
fn show_start(host: &mut Host<AppState>, said: &Said, is_prepared: bool) {
    let step: &str = match &said.stage {
        Stage::Prepares(step) if is_prepared && !said.needs_rust && said.trouble.is_none() && said.mistakes.is_empty() => step,
        _ => "",
    };
    host.ui.set_visible(NAMES.starting, !step.is_empty());
    host.ui.set_visible(NAMES.build_log, !step.is_empty());
    host.ui.set_text(NAMES.starting_note, match step.starts_with(GETS_RINKO) {
        true => "Rinko runs your app and updates your app each time you save.",
        false => "First start can take a minute or more. Afterwards, hot reload is instant.",
    });
    host.ui.set_visible(NAMES.built_so_far, said.built.is_some());
    if let Some(Built { done, of }) = said.built {
        host.ui.set_value(NAMES.built_bar.root, done as f32 * 100.0 / of.max(1) as f32);
        host.ui.set_text(NAMES.built_count, &format!("{done} of {of}"));
    }
    show_lines(host, NAMES.build_log, &said.build_log);
}

/// Shows `lines` in the Document `node`, unless it has them already: what is
/// selected in it stays.
fn show_lines(host: &mut Host<AppState>, node: NodeId, lines: &VecDeque<String>) {
    let text: String = lines.iter().map(String::as_str).collect::<Vec<&str>>().join("\n");
    if host.ui.source_of(node) != Some(&text) {
        host.ui.set_text(node, &text);
    }
}

/// What happens in the run now, in a few words.
fn now_in_words(said: &Said, place: Option<GuestPlace>) -> String {
    if said.is_stopped {
        return "App stopped".to_string();
    }
    if said.needs_rust {
        return "Waiting for you to install Rust".to_string();
    }
    match (&said.stage, said.change_ms) {
        (Stage::Prepares(step), _) if step.is_empty() => "Starting your app…".to_string(),
        (Stage::Prepares(step), _) => step_in_words(step),
        (Stage::Runs, _) if place == Some(GuestPlace::Waiting) => "App is restarting…".to_string(),
        (Stage::Runs, _) if said.is_behind => "App is not responding. Changes will show once app responds".to_string(),
        (Stage::Runs, _) if said.changes_wait.as_deref() == Some(BUILDS_THE_CRATES) => format!("App is running. {}", step_in_words(BUILDS_THE_CRATES)),
        (Stage::Runs, _) if said.changes_wait.is_some() => "App is running. Your changes will show in a moment".to_string(),
        (Stage::Runs, None) => if said.started_again.is_some() { "App restarted" } else { "App is running" }.to_string(),
        (Stage::Runs, Some(ms)) => {
            let took: String = if ms < 1000.0 { format!("{ms:.0} ms") } else { format!("{:.1} s", ms / 1000.0) };
            format!("{} in {took}", if said.started_again.is_some() { "App restarted" } else { "App updated" })
        }
        (Stage::Ended(Some(0)), _) => "App ended".to_string(),
        (Stage::Ended(Some(code)), _) => format!("App ended with code {code}"),
        (Stage::Ended(None), _) => "App crashed".to_string(),
        (Stage::Over, _) => if said.has_run { "App ended" } else { "App couldn't start" }.to_string(),
    }
}

/// Why the program started again, for the person who wonders where what they
/// did in it is.
fn start_in_markdown(started_again: &StartedAgain) -> String {
    /// A type that many others hold changes them all.
    const NAMED: usize = 3;
    let StartedAgain { changed, why } = started_again;
    let mut names: Vec<String> = changed.iter().take(NAMED).map(|name| format!("`{name}`")).collect();
    if changed.len() > NAMED {
        names.push(format!("{} more", changed.len() - NAMED));
    }
    let types: String = match names.split_last() {
        None => String::new(),
        Some((only, [])) => format!("{only} changed and "),
        Some((last, others)) => format!("{} and {last} changed and ", others.join(", ")),
    };
    format!("App restarted because {types}Rinko couldn't keep the app's values: {}.", escaped(why.trim_end_matches('.')))
}

/// A file Rinko names, as the page of the project in the folder `project` names
/// it, and as a line shows it.
pub fn place_in_project(project: &Path, file: &Path) -> (String, String) {
    // One the compiler names from the project's folder.
    let file: &Path = &project.join(file);
    match key_of(project, file) {
        Some(path) => (path.clone(), path),
        // One beside the project is named by its file alone.
        None => (path_text(file), file.file_name().unwrap_or_default().to_string_lossy().into_owned()),
    }
}

/// Where the program panicked and its mistakes, a line each: its place, then
/// what it is. The place is a link when the file
/// `is_there`; a panic may be in a file of Rust's own that is not. `project`:
/// the project's folder, as Rinko names files in it. `places` gets where each
/// link leads.
pub fn mistakes_in_markdown(said: &Said, project: &Path, is_there: impl Fn(&Path) -> bool, places: &mut Vec<(String, u32)>) -> String {
    let mut place_of = |file: &Path, line: u32| {
        let (path, shown): (String, String) = place_in_project(project, file);
        let line_shown: String = if line == 0 { String::new() } else { format!(":{line}") };
        let shown: String = escaped(&shown) + &line_shown;
        if !is_there(&project.join(file)) {
            return shown;
        }
        places.push((path, line));
        format!("[{shown}]({PLACE}{})", places.len() - 1)
    };
    let mut lines: Vec<String> = Vec::new();
    if let Some(panic) = &said.panic {
        // A function that was stopped ends as a panic does, and says so.
        let what: String = if panic.message.starts_with("stopped") { escaped(&panic.message) } else { format!("panicked: {}", escaped(&panic.message)) };
        lines.push(format!("{} {what}", place_of(&panic.file, panic.line)));
    }
    for mistake in &said.mistakes {
        let what: String = if mistake.is_limit { format!("Rinko can't run this code live: {}", escaped(&mistake.text)) } else { escaped(&mistake.text) };
        let of: String = mistake.function.as_ref().filter(|_| mistake.line == 0).map(|name| format!(" (in `{name}`)")).unwrap_or_default();
        lines.push(format!("{} {what}{of}", place_of(&mistake.file, mistake.line)));
    }
    lines.join(HARD_BREAK)
}

/// `text` as Markdown that shows it as it is, but for what is in backticks,
/// which shows as code.
fn escaped(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    let mut is_code: bool = false;
    for letter in text.chars() {
        is_code ^= letter == '`';
        match letter {
            '\n' | '\r' => out.push(' '),
            '\\' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~' | '#' | '|' if !is_code => out.extend(['\\', letter]),
            _ => out.push(letter),
        }
    }
    out
}

impl Page<AppState> for LivePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        for node in [NAMES.app.node(), NAMES.edge] {
            host.ui.runtime.set_prop(node, prop::HALIGN, Halign::Center);
            host.ui.runtime.set_prop(node, prop::VALIGN, Valign::Center);
        }
        if host.app.settings.live.shows_tests {
            self.show_tests(host, true);
        }
        self.follow(host);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.is_output_new = false;
        self.follow(host);
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.waits_for_window || self.is_output_new
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_keyboard_due) {
            self.take_keyboard(host);
        }
        self.size_app(host);
    }

    fn before_draw(&mut self, host: &mut Host<AppState>, gpu: &mut PageGpu) {
        self.run.borrow_mut().before_draw(host, gpu);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::App => self.run.borrow_mut().app.handle(event.kind),
            Handler::SizePicked(size) => {
                LivePage::keep_pick(host, |picks| picks.size = size.into());
                self.size_app(host);
            }
            Handler::OrientationPicked(orientation) => {
                LivePage::keep_pick(host, |picks| picks.orientation = orientation.into());
                self.size_app(host);
            }
            Handler::WindowPressed => self.run.borrow_mut().change_window(),
            Handler::StartPressed if self.run.borrow().is_asleep() => {
                host.with_parent_page(|project: &mut ProjectPage, host| project.start_live(host));
                self.take_keyboard(host);
            }
            Handler::StartPressed => self.run.borrow_mut().start_again(),
            Handler::StopPressed => self.run.borrow_mut().stop(host.ui),
            Handler::NeededGot => needed::get(host, &[Needed::Rust]),
            Handler::NeededLookedFor => host.app.look_for_needed(true),
            Handler::OutputToggled(is_on) => LivePage::keep_pick(host, |picks| picks.shows_output = is_on),
            Handler::TestsToggled(is_on) => {
                LivePage::keep_pick(host, |picks| picks.shows_tests = is_on);
                self.show_tests(host, is_on);
            }
            Handler::OutputSized(height) => LivePage::keep_pick(host, |picks| picks.output_height = Some(height.round().max(0.0) as u32)),
            Handler::MistakePressed(link) => {
                let place: Option<usize> = host.ui.link_url(NAMES.mistakes, link).and_then(|address| address.strip_prefix(PLACE)?.parse().ok());
                let Some((path, line)) = place.and_then(|place| self.places.get(place)).cloned() else { return };
                self.go_to(host, path, line);
            }
        }
        // What the press did shows in this frame.
        self.follow(host);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_run::{Mistake, Panic};

    fn mistake(file: &str, line: u32, text: &str, is_limit: bool) -> Mistake {
        Mistake { file: file.into(), line, text: text.to_string(), function: Some("game::step".to_string()), is_limit }
    }

    /// Red when a sign in a mistake's words is taken for Markdown, a file
    /// beside the project gets no link, or one that is not there does.
    #[test]
    fn each_mistake_is_a_line_with_a_link_to_its_place() {
        let said = Said {
            panic: Some(Panic { message: "index 3 of [_; 3]".to_string(), file: "src/sky.rs".into(), line: 9 }),
            mistakes: vec![mistake("/games/moon/src/main.rs", 12, "expected `Vec<u8>`,\nfound *u8", false), mistake("/games/rules/src/lib.rs", 0, "inline assembly", true), mistake("/rustc/library/vec.rs", 7, "gone", false)],
            ..Said::default()
        };
        let mut places: Vec<(String, u32)> = Vec::new();
        let markdown: String = mistakes_in_markdown(&said, Path::new("/games/moon"), |file| !file.ends_with("vec.rs"), &mut places);
        assert_eq!(markdown.split(HARD_BREAK).collect::<Vec<&str>>(), [
            r"[src/sky.rs:9](place:0) panicked: index 3 of \[\_; 3\]",
            r"[src/main.rs:12](place:1) expected `Vec<u8>`, found \*u8",
            "[lib.rs](place:2) Rinko can't run this code live: inline assembly (in `game::step`)",
            "vec.rs:7 gone",
        ]);
        assert_eq!(places, [("src/sky.rs".to_string(), 9), ("src/main.rs".to_string(), 12), ("/games/rules/src/lib.rs".to_string(), 0)]);
    }

    #[test]
    fn the_run_says_what_it_does_now() {
        let now = |stage: Stage| now_in_words(&Said { stage, ..Said::default() }, None);
        assert_eq!([now(Stage::Prepares(String::new())), now(Stage::Prepares("reading your app's source".to_string())), now(Stage::Prepares(BUILDS_THE_CRATES.to_string()))], ["Starting your app…", "Reading your app's source…", "Building the crates your app uses…"]);
        assert_eq!(now_in_words(&Said { needs_rust: true, ..Said::default() }, None), "Waiting for you to install Rust");
        assert_eq!([now(Stage::Runs), now(Stage::Ended(Some(0))), now(Stage::Ended(Some(3))), now(Stage::Ended(None)), now(Stage::Over)], ["App is running", "App ended", "App ended with code 3", "App crashed", "App couldn't start"]);
        let changed = |change_ms: Option<f32>, started_again: Option<StartedAgain>| now_in_words(&Said { stage: Stage::Runs, change_ms, started_again, ..Said::default() }, None);
        let again = || Some(StartedAgain { changed: Vec::new(), why: String::new() });
        assert_eq!([changed(Some(12.4), None), changed(Some(1240.0), None), changed(Some(80.0), again()), changed(None, again())], ["App updated in 12 ms", "App updated in 1.2 s", "App restarted in 80 ms", "App restarted"]);
        let waits = |stage: Stage, step: &str| now_in_words(&Said { stage, changes_wait: Some(step.to_string()), ..Said::default() }, None);
        assert_eq!([waits(Stage::Runs, "reading your app's source"), waits(Stage::Runs, BUILDS_THE_CRATES), waits(Stage::Ended(None), "")], ["App is running. Your changes will show in a moment", "App is running. Building the crates your app uses…", "App crashed"]);
        assert_eq!(now_in_words(&Said { stage: Stage::Runs, is_behind: true, change_ms: Some(12.4), ..Said::default() }, None), "App is not responding. Changes will show once app responds");
    }

    #[test]
    fn a_start_is_said_first_then_its_reason() {
        let told = |changed: &[&str], why: &str| start_in_markdown(&StartedAgain { changed: changed.iter().map(ToString::to_string).collect(), why: why.to_string() });
        assert_eq!(
            told(&["app::Enemy"], "`since` of `app::Enemy`, which the program holds in `app::Game`: `std::time::Instant` has no `Default`"),
            "App restarted because `app::Enemy` changed and Rinko couldn't keep the app's values: `since` of `app::Enemy`, which the program holds in `app::Game`: `std::time::Instant` has no `Default`.",
        );
        assert_eq!(told(&["A", "B"], "a *mut u8"), r"App restarted because `A` and `B` changed and Rinko couldn't keep the app's values: a \*mut u8.");
        assert_eq!(told(&["A", "B", "C", "D", "E"], "no."), "App restarted because `A`, `B`, `C` and 2 more changed and Rinko couldn't keep the app's values: no.");
        assert_eq!(told(&[], "a change came while the program had no frames"), "App restarted because Rinko couldn't keep the app's values: a change came while the program had no frames.");
    }
}
