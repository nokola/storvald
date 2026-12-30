//! A project's program while it runs live, as its pane of the project's page
//! shows it. Picture: `ui/live_page.gogo`; the program and what is known of it
//! are `live_run`'s.
//!
//! The program is as good here as in a window of its own: it draws every
//! picture itself, in the size of its box, and hears the mouse, the fingers, a
//! pen and every key (`turbodot::inside`). "Own window", while it is on, gives
//! it one, and it goes on there as it is.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rinko_talk::MistakeKind;
use rinko_talk::run::Answer;
use turbodot::gogo::prop::{Halign, Sizing, Valign};
use turbodot::gogo::runtime::DISABLED;
use turbodot::gogo::{EventKind, HoverPhase, Key, Phase, PointEpx, PointPx, Visibility};
use turbodot::inside::{AnotherVersion, GuestPlace};
use turbodot::prelude::*;

use crate::AppState;
use crate::ai_files::path_text;
use crate::end_in_view::EndInView;
use crate::live_pick::{Line, LiveBox, LivePick};
use crate::live_program::{LiveProgram, LivePrograms};
use crate::live_run::{Built, LiveRun, Said, Stage, StartedAgain, turbodot_of};
use crate::live_tests_page::LiveTestsPage;
use crate::live_words::{HotReload, Words, built_ahead, hot_reload_note, listed, of_another_turbodot};
use crate::needed::{self, Missing, Needed};
use crate::pane_kind::LIVE_PATH;
use crate::pick_tool::Picking;
use crate::project_files::key_of;
use crate::project_page::ProjectPage;
use crate::quiet_build::QuietBuild;
use crate::screen_size::{fit_in, picks_are_settings, screen_of};
use crate::settings::{LiveLook, PreviewSize};
use crate::ui::live_page::{Handler, NAMES, Orientation, PAGE, Size};

/// How high the output is until the person drags its bar.
const OUTPUT_HEIGHT_EPX: u32 = 160;

/// How thick the line around a screen picked is.
const EDGE: Epx = Epx(1.0);

/// How long after "Run" its button takes no press for "Stop": the second one of
/// a double click.
const STOPS_AFTER: Duration = Duration::from_millis(500);

/// A line break inside a Markdown paragraph: two spaces at a line's end.
const HARD_BREAK: &str = "  \n";

/// What the address of a link of the mistakes begins with, before its place in
/// `LivePage::places`.
pub const PLACE: &str = "place:";

picks_are_settings!(Size, Orientation);

/// What the page shows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// `Said::version`, without the answers.
    version: u64,
    is_running: bool,
    /// Nobody has run it yet (`LiveRun::is_asleep`).
    is_asleep: bool,
    /// The person has to pick one of several programs first.
    needs_pick: bool,
    /// How many of its crates are built meanwhile (`QuietBuild::progress`).
    built_ahead: Option<Option<Built>>,
    place: Option<GuestPlace>,
    /// The program has no window: what it prints takes all the room.
    is_console: bool,
    /// The program can't be shown here (`LiveRun::another_version`).
    another_version: Option<AnotherVersion>,
    has_shown_itself: bool,
    /// The side of its switch.
    has_hot_reload: bool,
    /// The program that runs said that its pages follow their `.gogo` files.
    is_following_page_files: bool,
    /// The program couldn't start with it, and may without.
    may_start_without: bool,
    picks: LiveLook,
    missing: Missing,
}

/// The page of a program that runs live.
pub struct LivePage {
    run: Rc<RefCell<LiveRun>>,
    look: Option<Look>,
    /// The programs its two lists of them show, and the place of the one that
    /// "Run" runs.
    shown_programs: Option<(Rc<LivePrograms>, Option<usize>)>,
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
    /// `LiveRun::can_run` as of the last frame.
    could_run: Option<bool>,
    /// When the person pressed "Run" last.
    ran_at: Option<Instant>,
    pick: LivePick,
    /// Pick's cover lies over the program and takes the mouse.
    has_cover: bool,
    /// `AppState::file_typing_count` as of the last frame, for `follow_ctrl`.
    file_typing_seen: u64,
    /// `TypedGogo::changes` as of the last frame.
    typed_seen: u64,
}

impl Look {
    /// The program is here and answers what is at a place of it.
    fn can_pick(&self) -> bool {
        self.is_running && self.has_hot_reload && self.has_shown_itself && self.another_version.is_none() && self.place == Some(GuestPlace::Inside)
    }
}

impl LivePage {
    /// The page of `run`. `is_keyboard_due`: the person opened it, and uses the
    /// program next.
    pub fn new(run: Rc<RefCell<LiveRun>>, is_keyboard_due: bool) -> LivePage {
        LivePage { run, look: None, shown_programs: None, places: Vec::new(), output_end: EndInView::default(), log_end: EndInView::default(), is_output_new: false, waits_for_window: false, is_keyboard_due, could_run: None, ran_at: None, pick: LivePick::default(), has_cover: false, file_typing_seen: 0, typed_seen: 0 }
    }

    /// Gives the program the keyboard: its pane was picked. Where nothing of it
    /// runs, "Run" has it, for Enter, or the first program to pick.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        let to_pick: Option<NodeId> = self.look.filter(|look| look.needs_pick).and_then(|_| host.ui.rows(NAMES.programs_to_pick).first().copied());
        host.focus(if self.run.borrow().can_run() { to_pick.unwrap_or(NAMES.run_or_stop) } else { NAMES.app.node() });
    }

    /// Hands the keyboard from the program to "Run" as it ends, and back as it
    /// starts. It stays where it is when the person writes elsewhere.
    fn keyboard_follows(&mut self, host: &mut Host<AppState>) {
        let can_run: bool = self.run.borrow().can_run();
        let has_changed: bool = self.could_run.replace(can_run).is_some_and(|could| could != can_run);
        if has_changed && (has_keyboard(host) || host.ui.input.focused() == Some(NAMES.run_or_stop)) {
            self.take_keyboard(host);
        }
    }

    fn run_or_stop(&mut self, host: &mut Host<AppState>) {
        if self.run.borrow().can_run() {
            self.run(host);
        } else if self.ran_at.is_none_or(|at| at.elapsed() >= STOPS_AFTER) {
            self.run.borrow_mut().stop(host.ui);
        }
    }

    fn run(&mut self, host: &mut Host<AppState>) {
        self.ran_at = Some(Instant::now());
        let is_asleep: bool = self.run.borrow().is_asleep();
        if is_asleep {
            // Its own project starts it: in another project's page it is a
            // guest.
            let of: PathBuf = self.run.borrow().project.clone();
            ProjectPage::with_project_page(host, &of, |project, host| project.start_live(host));
        } else {
            self.run.borrow_mut().start_again();
        }
        self.take_keyboard(host);
    }

    /// Has "Run" run the program at this place among the project's from now on.
    fn pick_program(&mut self, host: &mut Host<AppState>, at: usize) {
        let mut run = self.run.borrow_mut();
        let Some(program) = run.programs.all.get(at).cloned() else { return };
        // The list may have been open as the program started.
        let is_other: bool = self.shown_programs.as_ref().is_none_or(|(_, picked)| *picked != Some(at));
        if !is_other || !run.can_run() {
            return;
        }
        run.forget_run(host.ui);
        let project: PathBuf = run.project.clone();
        drop(run);
        // One that can't be written is kept for this run of Storvald alone.
        if let Err(why) = host.app.pick_program(&project, program) {
            log::warn!("STORVALD_SETTINGS not written: {why}");
        }
        self.show_tests_if_picked(host);
        self.follow(host);
        self.take_keyboard(host);
    }

    /// Runs the program without hot reload, now and from now on.
    fn run_without_reload(&mut self, host: &mut Host<AppState>) {
        self.set_hot_reload(host, false);
        // One that got ready to run does so again by now.
        if self.run.borrow().can_run() {
            self.run(host);
        } else {
            self.take_keyboard(host);
        }
    }

    /// Opens a file of the project beside the program. `path`: as the project's
    /// page names it; `line`: 0 for the file alone.
    pub fn go_to(&mut self, host: &mut Host<AppState>, path: String, line: u32) {
        let of: PathBuf = self.run.borrow().project.clone();
        host.with_parent_page(|project: &mut ProjectPage, host| project.go_beside_pane_of(host, &of, LIVE_PATH, &path, (line > 0).then(|| line.into())));
    }

    /// `go_to`, for the line of a box that Pick picked in the program
    /// (`ProjectPage::go_beside_live_pick`).
    fn go_to_picked(&mut self, host: &mut Host<AppState>, path: String, line: u32) {
        let of: PathBuf = self.run.borrow().project.clone();
        host.with_parent_page(|project: &mut ProjectPage, host| project.go_beside_live_pick(host, &of, path, (line > 0).then(|| line.into())));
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

    /// The tests go with the program's hot reload: Rinko makes the code of both.
    fn show_tests_if_picked(&self, host: &mut Host<AppState>) {
        let has_hot_reload: bool = host.app.settings.has_hot_reload(&self.run.borrow().project);
        self.show_tests(host, host.app.settings.live.shows_tests && has_hot_reload);
    }

    /// Has the program run with hot reload from now on, or without.
    fn set_hot_reload(&mut self, host: &mut Host<AppState>, is_on: bool) {
        let project: PathBuf = self.run.borrow().project.clone();
        // One that can't be written is kept for this run of Storvald alone.
        if let Err(why) = host.app.set_hot_reload(&project, is_on) {
            log::warn!("STORVALD_SETTINGS not written: {why}");
        }
        self.show_tests_if_picked(host);
    }

    /// Shows what is new in the run.
    fn follow(&mut self, host: &mut Host<AppState>) {
        let run = self.run.borrow();
        let may_show_itself: bool = run.may_show_itself();
        let may_start_without: bool = run.may_start_without_reload();
        let said = run.said();
        // One that has just started again, or was stopped, is what it was
        // before.
        let was_console: bool = self.look.is_some_and(|look| look.is_console);
        let is_undecided: bool = run.place().is_none() || may_show_itself;
        let is_ready: bool = !matches!(said.stage, Stage::Prepares(_));
        let another_version: Option<AnotherVersion> = run.another_version();
        let is_of_another_version: bool = another_version.is_some();
        // One that never ran has nothing to show: `trouble` says why.
        let has_output: bool = said.has_run || said.trouble.is_none() || said.lines.iter().any(|line| !line.is_empty());
        let is_console: bool = is_ready && has_output && !may_start_without && !run.has_shown_itself() && !is_of_another_version && (was_console || !is_undecided);
        self.waits_for_window = may_show_itself && !is_console && !is_of_another_version;
        let to_run: Option<&LiveProgram> = run.programs.to_run(host.app.settings.picked_program(&run.project));
        let picked: Option<usize> = to_run.and_then(|program| run.programs.all.iter().position(|one| one == program));
        if self.shown_programs.as_ref().is_none_or(|(programs, before)| *before != picked || *programs != run.programs) {
            show_programs(host, &run.programs.labels(&run.project), picked);
            self.shown_programs = Some((run.programs.clone(), picked));
        }
        let look: Look = Look { version: said.version - said.answer_count, is_running: said.stage == Stage::Runs && !said.is_stopped, is_asleep: run.is_asleep(), needs_pick: picked.is_none() && run.programs.all.len() > 1, built_ahead: if run.is_asleep() { host.app.quiet_build(&run.project).and_then(QuietBuild::progress) } else { None }, place: run.place(), is_console, another_version, has_shown_itself: run.has_shown_itself(), has_hot_reload: host.app.settings.has_hot_reload(&run.project), is_following_page_files: run.app.guest().is_some_and(|guest| guest.is_following_page_files()), may_start_without, picks: host.app.settings.live, missing: host.app.missing };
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
            show(host, &said, &look, &run.project);
        }
        self.output_end.keep_of_new_text(host.ui, NAMES.printed, is_news);
        self.log_end.keep_of_new_text(host.ui, NAMES.build_log, is_news);
        drop(said);
        drop(run);
        self.keyboard_follows(host);
    }

    /// Whether the program can be picked in now.
    fn can_pick(&self) -> bool {
        self.look.is_some_and(|look| look.can_pick())
    }

    /// Turns Pick on or off, whose cover over the program takes the mouse.
    fn set_picking(&mut self, host: &mut Host<AppState>, picking: Picking) {
        self.pick.set(picking);
        host.ui.set_checked(NAMES.pick, self.pick.tool.is_on());
    }

    /// Pick is on while Ctrl is held with the mouse over the program and "Debug
    /// keys" is on, also while the program has the keyboard. Not while Pick's
    /// button has it on (`PickTool::follow_ctrl`).
    ///
    /// Needed with "Debug keys" off so that Ctrl+click works in a program that
    /// has it, and a game that crouches with Ctrl keeps its mouse: Ctrl is a
    /// key of the program then, as all others are.
    fn follow_ctrl(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        let has_debug_keys: bool = host.app.settings.live.has_debug_keys;
        let over_app: Option<PointEpx> = mouse_over_app(host).filter(|_| self.can_pick() && has_debug_keys);
        // The person typed in a file with the mouse lying over the program: the
        // next Ctrl may be held for a key, such as Ctrl+S.
        let typing: u64 = host.app.file_typing_count;
        if std::mem::replace(&mut self.file_typing_seen, typing) != typing {
            self.pick.tool.typed(over_app);
        }
        if let Some(picking) = self.pick.tool.follow_ctrl(host.device.mods().ctrl, over_app, dt_sec) {
            self.set_picking(host, picking);
        }
    }

    /// Follows the caret in the `.gogo` file in use: the boxes that its line makes
    /// in the program are outlined, unless Reveal is off in the previews. Not while
    /// the person uses the program.
    fn follow_caret(&mut self, host: &mut Host<AppState>) {
        let mut line: Option<Line> = None;
        if host.app.settings.preview.reveals_line && !has_keyboard(host) {
            // A press on this page's own tools leaves the outlines.
            let before: Option<&Line> = self.pick.line();
            let run = self.run.borrow();
            host.with_parent_page(|project: &mut ProjectPage, host| line = if project.is_pane_in_use(&run.project, LIVE_PATH) { before.cloned() } else { project.gogo_line_in_use_of(host, &run.project) });
        }
        self.pick.follow_line(line);
        let typed: u64 = host.app.typed_gogo.changes();
        if std::mem::replace(&mut self.typed_seen, typed) != typed {
            self.pick.text_typed();
        }
    }

    /// Takes in what the program said of its boxes, asks the next question, and
    /// draws the outlines.
    fn follow_pick(&mut self, host: &mut Host<AppState>) {
        let can_pick: bool = self.can_pick();
        let has_cover: bool = can_pick && self.pick.tool.is_on();
        host.ui.set_visible(NAMES.picker, has_cover);
        if !std::mem::replace(&mut self.has_cover, has_cover) && has_cover {
            // The mouse may be at rest: no hover says where it is.
            self.pick.point(mouse_over_app(host).map(|at| self.run.borrow().app.place_in_guest(at)));
        }
        if !can_pick {
            self.pick.forget_program();
        }
        let answer: Option<Answer> = self.run.borrow().said().answer.clone();
        let picked: Option<LiveBox> = answer.and_then(|answer| self.pick.hear(&answer).cloned());
        let run = self.run.borrow();
        if can_pick && let Some((number, words)) = self.pick.next_question() {
            run.ask(number, &["at", &words, "px"]);
        }
        host.ui.set_marks_in(NAMES.app, &self.pick.outlines(|rect| run.app.rect_in_box(rect)));
        let place: Option<(String, u32)> = picked.map(|LiveBox { written, .. }| (place_in_project(&run.on_disk, &written.file).0, written.line));
        drop(run);
        if let Some((path, line)) = place {
            self.go_to_picked(host, path, line);
        }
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
        let mut size_boxes = |width: Sizing, height: Sizing| {
            for node in [NAMES.app.node(), NAMES.picker] {
                rt.set_prop(node, prop::WIDTH, width);
                rt.set_prop(node, prop::HEIGHT, height);
            }
        };
        match on_screen {
            None => size_boxes(Sizing::Fill(1.0), Sizing::Fill(1.0)),
            Some((size, _)) => {
                let [w, h]: [Epx; 2] = [size.w, size.h].map(|side| Epx(side as f32 / px_per_epx.0));
                size_boxes(Sizing::Exact(w), Sizing::Exact(h));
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

/// Whether the program has the keyboard: the person uses it.
fn has_keyboard(host: &Host<AppState>) -> bool {
    host.ui.input.focused() == Some(NAMES.app.node())
}

/// Where the mouse is in the program's box.
fn mouse_over_app(host: &Host<AppState>) -> Option<PointEpx> {
    let app: RectEpx = host.ui.layout()?.rect(NAMES.app);
    host.device.mouse_at().filter(|at| app.contains(*at)).map(|at| at - app.origin())
}

/// Lists the project's programs, by their `labels`: under the question which of
/// them to run while none is `picked`, and then in the tools.
fn show_programs(host: &mut Host<AppState>, labels: &[String], picked: Option<usize>) {
    let item = |(at, label): (usize, &String)| Item::Record(vec![("label".to_string(), ItemValue::Str(label.clone())), ("is_picked".to_string(), ItemValue::Bool(Some(at) == picked))]);
    let items: Vec<Item> = labels.iter().enumerate().map(item).collect();
    for repeat in [NAMES.programs.node(), NAMES.programs_to_pick.node()] {
        // An error: two of one label, which has the folder where the name is not
        // enough.
        let _ = host.ui.set_items(repeat, &items);
    }
    host.ui.set_visible(NAMES.program, picked.is_some() && labels.len() > 1);
}

/// Shows how far the run is, what can be done with it, and what it printed.
fn show(host: &mut Host<AppState>, said: &Said, look: &Look, project: &Path) {
    let Look { is_asleep, place, is_console, another_version, picks, .. } = *look;
    let is_in_own_window: bool = place == Some(GuestPlace::InOwnWindow);
    let runs: bool = said.stage == Stage::Runs && !said.is_stopped;

    let hot_reload: HotReload = match (look.has_hot_reload, look.may_start_without) {
        (false, _) => HotReload::Off,
        (true, true) => HotReload::Fails,
        (true, false) => HotReload::On,
    };
    let words: Words = if is_asleep { Words::before_first_run(hot_reload) } else { Words::of(said, place, hot_reload) };
    let needs_pick: bool = look.needs_pick && words.can_run;
    let words: Words = if needs_pick { Words::before_pick() } else { words };
    show_words(host, &words, said, is_console);
    host.ui.set_visible(NAMES.how_to_run, words.can_run && !needs_pick);
    host.ui.set_visible(NAMES.pick_program, needs_pick);
    let ahead: String = look.built_ahead.map(built_ahead).unwrap_or_default();
    host.ui.set_text(NAMES.ahead, &ahead);
    host.ui.set_visible(NAMES.ahead, !ahead.is_empty());
    let off: [(NodeId, bool); 6] = [
        (NAMES.run_or_stop, needs_pick),
        // The one that runs is stopped first.
        (NAMES.program, !words.can_run),
        // It shows whatever the button says.
        (NAMES.output, is_console || is_asleep),
        (NAMES.tests, is_asleep || !look.has_hot_reload),
        (NAMES.pick, !look.can_pick()),
        // Without hot reload the program answers nothing of its boxes: Ctrl
        // picks none, and the hint says so.
        (NAMES.debug_keys, !look.has_hot_reload),
    ];
    let of_screen = NAMES.orientation.radios().iter().map(|radio| (*radio, picks.size == PreviewSize::Fill));
    for (node, is_off) in off.into_iter().chain(of_screen) {
        host.ui.runtime.set_state(node, DISABLED, is_off);
    }
    host.ui.runtime.pick(NAMES.size, Size::from(picks.size));
    host.ui.runtime.pick(NAMES.orientation, Orientation::from(picks.orientation));
    host.ui.set_checked(NAMES.output, picks.shows_output);
    host.ui.set_checked(NAMES.debug_keys, picks.has_debug_keys && look.has_hot_reload);
    host.ui.set_checked(NAMES.own_window, picks.runs_in_own_window);
    // Nothing of a program that can't be picked in is picked with Ctrl. With
    // hot reload off the person can change that, so the hint says how.
    let hint: &str = match (look.can_pick(), look.has_hot_reload) {
        (true, _) => "Ctrl+click pick, Ctrl+P go to file",
        (false, true) => "Ctrl+P go to file",
        (false, false) => "Ctrl+P go to file. Turn hot reload on to pick with Ctrl+click",
    };
    host.ui.set_text(NAMES.debug_keys_hint, hint);
    host.ui.set_visibility(NAMES.debug_keys_hint, if picks.has_debug_keys { Visibility::Visible } else { Visibility::SpaceOnly });
    host.ui.set_checked(NAMES.hot_reload.root, look.has_hot_reload);
    let hot_reload_note: &str = hot_reload_note(look.has_hot_reload, runs && look.is_following_page_files, runs && is_in_own_window);
    host.ui.set_text(NAMES.hot_reload_note, hot_reload_note);
    host.ui.set_visible(NAMES.hot_reload_note, !hot_reload_note.is_empty());
    host.ui.set_visible(NAMES.run_without, hot_reload == HotReload::Fails && !is_asleep);
    host.ui.set_visible(NAMES.pick, look.has_shown_itself && another_version.is_none());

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
    let of_another_version: String;
    let note: &str = match (&said.stage, another_version) {
        _ if words.can_run || !words.title.is_empty() => "",
        _ if is_in_own_window => "App running in separate window.",
        (Stage::Runs, Some(version)) if runs => {
            // Read at a change of what the pane shows, not each frame.
            let of_app: Option<String> = if version == AnotherVersion::Newer { turbodot_of(project) } else { None };
            of_another_version = of_another_turbodot(version, env!("CARGO_PKG_VERSION"), of_app.as_deref());
            &of_another_version
        }
        _ => "",
    };
    host.ui.set_text(NAMES.note, note);
    host.ui.set_visible(NAMES.note, !note.is_empty());

    show_lines(host, NAMES.printed, &said.lines);
    // Rinko's last words, where they are all there is to say why.
    let says_why: bool = look.may_start_without && said.trouble.is_none() && said.mistakes.is_empty() && !said.lines.is_empty();
    let shows_printed: bool = (is_console || says_why || picks.shows_output) && !is_asleep;
    let shows_tests: bool = picks.shows_tests && look.has_hot_reload && !is_asleep;
    host.ui.set_checked(NAMES.tests, picks.shows_tests && look.has_hot_reload);
    for (node, shows) in [(NAMES.printed, shows_printed), (NAMES.tests_edge, shows_printed && shows_tests), (NAMES.tests_page.node(), shows_tests), (NAMES.under, shows_printed || shows_tests)] {
        host.ui.set_visible(node, shows);
    }
    let height: Sizing = if is_console { Sizing::Fill(1.0) } else { Sizing::Exact(Epx(picks.output_height.unwrap_or(OUTPUT_HEIGHT_EPX) as f32)) };
    host.ui.runtime.set_prop(NAMES.under, prop::HEIGHT, height);
}

/// Shows what the run says, and how far a start is, over what cargo writes
/// meanwhile.
fn show_words(host: &mut Host<AppState>, words: &Words, said: &Said, is_console: bool) {
    let Words { title, can_run, note, step, waits, again, aside } = words;
    let line: String = if is_console { words.as_line() } else { String::new() };
    let in_places: [(NodeId, &str); 6] = [(NAMES.now, aside), (NAMES.message_title, title), (NAMES.message_note, note), (NAMES.step, step), (NAMES.waits, waits), (NAMES.output_message, &line)];
    for (node, words) in in_places {
        host.ui.set_text(node, words);
        host.ui.set_visible(node, !words.is_empty());
    }
    host.ui.set_visible(NAMES.message, *can_run || !title.is_empty());
    host.ui.set_visible(NAMES.how_to_run, *can_run);
    host.ui.set_text(NAMES.run_again_text, again);
    host.ui.set_text(NAMES.output_run_again, again);
    host.ui.set_visible(NAMES.run_again, !again.is_empty() && !is_console);
    host.ui.set_visible(NAMES.output_again, !again.is_empty() && is_console);
    host.ui.set_text(NAMES.run_or_stop_text, if *can_run { "Run" } else { "Stop" });
    host.ui.set_visible(NAMES.run_sign, *can_run);
    host.ui.set_visible(NAMES.stop_sign, !can_run);
    host.ui.set_visible(NAMES.build_log, !step.is_empty());
    host.ui.set_visible(NAMES.built_so_far, said.built.is_some() && !step.is_empty());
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

/// Why the program started again, for the person who wonders where what they
/// did in it is.
fn start_in_markdown(started_again: &StartedAgain) -> String {
    let StartedAgain { changed, why } = started_again;
    let why: String = escaped(why.trim_end_matches('.'));
    match listed(changed) {
        None => format!("App restarted because {why}."),
        Some(types) => format!("App restarted because {types} changed and the app's values couldn't be kept: {why}."),
    }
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
        let what: String = if mistake.kind == MistakeKind::Limit { format!("Can't run this code live: {}", escaped(&mistake.text)) } else { escaped(&mistake.text) };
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
        for node in [NAMES.app.node(), NAMES.picker, NAMES.edge] {
            host.ui.runtime.set_prop(node, prop::HALIGN, Halign::Center);
            host.ui.runtime.set_prop(node, prop::VALIGN, Valign::Center);
        }
        // As the title over them.
        host.ui.runtime.set_prop(NAMES.needed.says, prop::HORIZONTAL_ALIGNMENT, Halign::Center);
        host.ui.runtime.set_prop(NAMES.needed.buttons, prop::HALIGN, Halign::Center);
        self.show_tests_if_picked(host);
        self.follow(host);
    }

    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        self.is_output_new = false;
        self.follow(host);
        self.follow_ctrl(host, dt_sec);
        self.follow_caret(host);
        self.follow_pick(host);
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.waits_for_window || self.is_output_new || self.pick.needs_frames(self.can_pick())
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_keyboard_due) {
            self.take_keyboard(host);
        }
        self.size_app(host);
    }

    fn before_draw(&mut self, host: &mut Host<AppState>, gpu: &mut PageGpu) {
        let mut run = self.run.borrow_mut();
        run.before_draw(host, gpu);
        self.pick.picture_came(run.app.guest().map_or(0, |guest| guest.picture_count()));
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // With "Debug keys" on, Ctrl+P is Storvald's though the program has
            // the keyboard: the file picked opens beside the program.
            Handler::App => match event.kind {
                EventKind::Key { key: Key::Char('p'), mods } if mods.ctrl && !mods.alt && host.app.settings.live.has_debug_keys => {
                    let of: PathBuf = self.run.borrow().project.clone();
                    host.with_parent_page(|project: &mut ProjectPage, host| project.open_go_to_beside_live(host, &of));
                }
                kind => {
                    // A key typed in the program with the mouse lying over it:
                    // the next Ctrl may be held for a key of the program.
                    if matches!(kind, EventKind::Key { .. }) {
                        self.pick.tool.typed(mouse_over_app(host));
                    }
                    self.run.borrow_mut().app.handle(kind)
                }
            },
            Handler::DebugKeysToggled(is_on) => LivePage::keep_pick(host, |picks| picks.has_debug_keys = is_on),
            Handler::PickToggled(is_on) => self.set_picking(host, if is_on { Picking::ByButton } else { Picking::Off }),
            Handler::PickHovered => {
                let EventKind::Hover(phase, sample) = event.kind else { return };
                self.pick.point((phase == HoverPhase::Over).then(|| self.run.borrow().app.place_in_guest(sample.at)));
            }
            // The box there, and at the next click the one under it. Pick stays on
            // until it is turned off, for one box after another.
            Handler::PickPressed => {
                let EventKind::Pointer(Phase::Up, sample) = event.kind else { return };
                let on_it: PointPx = self.run.borrow().app.place_in_guest(sample.at);
                self.pick.click(sample.at, on_it);
            }
            // The program scrolls under the cover, or zooms: Ctrl turned Pick on as
            // it went down, before the wheel turned.
            Handler::PickTurned => {
                let EventKind::Wheel { mods, .. } = event.kind else { return };
                self.run.borrow_mut().app.handle(event.kind);
                self.pick.scrolls();
                if mods.ctrl {
                    self.pick.tool.ctrl_zooms();
                    self.follow_ctrl(host, 0.0);
                }
            }
            Handler::SizePicked(size) => {
                LivePage::keep_pick(host, |picks| picks.size = size.into());
                self.size_app(host);
            }
            Handler::OrientationPicked(orientation) => {
                LivePage::keep_pick(host, |picks| picks.orientation = orientation.into());
                self.size_app(host);
            }
            Handler::OwnWindowToggled(is_on) => {
                LivePage::keep_pick(host, |picks| picks.runs_in_own_window = is_on);
                self.run.borrow_mut().set_own_window(is_on);
            }
            Handler::RunAgainPressed => self.run(host),
            Handler::RunOrStopPressed => self.run_or_stop(host),
            Handler::ProgramPicked(at) => self.pick_program(host, at),
            Handler::NeededGot => needed::get(host, &[Needed::Rust]),
            Handler::NeededLookedFor => host.app.look_for_needed(true),
            Handler::HotReloadChanged(is_on) => self.set_hot_reload(host, is_on),
            Handler::RunWithoutPressed => self.run_without_reload(host),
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
        self.follow_pick(host);
    }
}

#[cfg(test)]
mod tests {
    use rinko_talk::{Mistake, Panic};

    use super::*;

    fn mistake(file: &str, line: u32, text: &str, kind: MistakeKind) -> Mistake {
        Mistake { file: file.into(), line, column: 1, text: text.to_string(), function: Some("game::step".to_string()), kind }
    }

    /// Red when a sign in a mistake's words is taken for Markdown, a file
    /// beside the project gets no link, or one that is not there does.
    #[test]
    fn each_mistake_is_a_line_with_a_link_to_its_place() {
        let said = Said {
            panic: Some(Panic { message: "index 3 of [_; 3]".to_string(), file: "src/sky.rs".into(), line: 9, calls: Vec::new() }),
            mistakes: vec![mistake("/games/moon/src/main.rs", 12, "expected `Vec<u8>`,\nfound *u8", MistakeKind::Waits), mistake("/games/rules/src/lib.rs", 0, "inline assembly", MistakeKind::Limit), mistake("/rustc/library/vec.rs", 7, "gone", MistakeKind::Waits)],
            ..Said::default()
        };
        let mut places: Vec<(String, u32)> = Vec::new();
        let markdown: String = mistakes_in_markdown(&said, Path::new("/games/moon"), |file| !file.ends_with("vec.rs"), &mut places);
        assert_eq!(markdown.split(HARD_BREAK).collect::<Vec<&str>>(), [
            r"[src/sky.rs:9](place:0) panicked: index 3 of \[\_; 3\]",
            r"[src/main.rs:12](place:1) expected `Vec<u8>`, found \*u8",
            "[lib.rs](place:2) Can't run this code live: inline assembly (in `game::step`)",
            "vec.rs:7 gone",
        ]);
        assert_eq!(places, [("src/sky.rs".to_string(), 9), ("src/main.rs".to_string(), 12), ("/games/rules/src/lib.rs".to_string(), 0)]);
    }

    #[test]
    fn a_start_is_said_first_then_its_reason() {
        let told = |changed: &[&str], why: &str| start_in_markdown(&StartedAgain { changed: changed.iter().map(ToString::to_string).collect(), why: why.to_string() });
        assert_eq!(
            told(&["app::Enemy"], "`since` of `app::Enemy`, which the program holds in `app::Game`: `std::time::Instant` has no `Default`"),
            "App restarted because `app::Enemy` changed and the app's values couldn't be kept: `since` of `app::Enemy`, which the program holds in `app::Game`: `std::time::Instant` has no `Default`.",
        );
        assert_eq!(told(&["A", "B"], "a *mut u8"), r"App restarted because `A` and `B` changed and the app's values couldn't be kept: a \*mut u8.");
        assert_eq!(told(&["A", "B", "C", "D", "E"], "no."), "App restarted because `A`, `B`, `C` and 2 more changed and the app's values couldn't be kept: no.");
        assert_eq!(told(&[], "a change came while the program had no frames"), "App restarted because a change came while the program had no frames.");
    }
}
