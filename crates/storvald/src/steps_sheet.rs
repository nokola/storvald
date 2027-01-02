//! The sheet over a chat: the steps of a group, one of them in full, or what
//! works beside Claude (docs/todo-claude.md/CL108). It lies over what was said,
//! so nothing there moves. Picture: `sheetLayer` in `ui/chat_page.gogo`.

use std::path::Path;

use turbodot::prelude::*;

use crate::AppState;
use crate::agent::{Background, Task};
use crate::chat::{Chat, Steps};
use crate::chat_text::about_task;
use crate::cut_text::whole_text;
use crate::steps::{Step, StepEnd, StepGroup, title_of};
use crate::ui::chat_page::NAMES;

/// What lies between the sheet and the edges of the talk, above and under it
/// (`margin=` in the page's file), with the sheet's own border.
const AROUND: Epx = Epx(26.0);

/// The height of the sheet's first line with a title of one line.
const ONE_LINE_HEAD: Epx = Epx(48.0);

/// The key of the row of the step at `at` in its group.
fn key_of(at: usize) -> ItemKey {
    ItemKey::from(at.to_string().as_str())
}

/// The group whose steps the sheet shows.
struct OpenGroup {
    /// Its number in the chat (`Chat::steps`).
    number: usize,
    /// Its steps that ended, and how far the chat's file was read for them.
    ended: Vec<Step>,
    read_to: u64,
    running: Vec<Step>,
    /// `Chat::steps_serial` as of then.
    serial: u64,
    /// The step that shows in full, by its place among those that ended and then
    /// those that run.
    opened: Option<usize>,
}

impl OpenGroup {
    fn step(&self, at: usize) -> Option<&Step> {
        self.ended.iter().chain(&self.running).nth(at)
    }

    /// Takes in what the chat has `now` beyond what was read.
    ///
    /// A step that shows in full stays it: once it ended it has another place.
    ///
    /// Returns whether that step is another now than it was.
    fn take(&mut self, now: Steps) -> bool {
        let opened: Option<Step> = self.opened.and_then(|at| self.step(at)).cloned();
        let ended_before: usize = self.ended.len();
        self.ended.extend(now.ended);
        (self.read_to, self.running) = (now.read_to, now.running);
        let Some(opened) = opened.filter(|_| self.opened.is_some_and(|at| at >= ended_before)) else { return false };
        // Two that run the same show the same.
        let new_ones = || self.ended.iter().chain(&self.running).enumerate().skip(ended_before);
        let running_first = new_ones().filter(|(at, _)| *at >= self.ended.len()).chain(new_ones().filter(|(at, _)| *at < self.ended.len()));
        self.opened = running_first.into_iter().find(|(_, step)| step.is_same_use_as(&opened)).map(|(at, _)| at);
        self.opened.and_then(|at| self.step(at)) != Some(&opened)
    }

    /// The rows of its steps, each with its place as its key.
    fn rows(&self) -> Vec<Item> {
        let row = |(at, step): (usize, &Step)| {
            let shows = |is_shown: bool| if is_shown { "visible" } else { "gone" }.to_string();
            let about: String = step.more_words();
            let end: StepEnd = step.end;
            let is_old: bool = end == StepEnd::NotKept;
            let fields = [
                ("key", at.to_string()),
                ("title_shows", shows(!step.is_untitled())),
                ("code_shows", shows(step.is_untitled())),
                ("title", step.words()),
                ("about_shows", shows(!about.is_empty())),
                ("about", about),
                ("time", step.end_and_time()),
                ("ring_shows", shows(end == StepEnd::Running)),
                ("worked_shows", shows(end == StepEnd::Worked)),
                ("failed_shows", shows(!is_old && !matches!(end, StepEnd::Running | StepEnd::Worked))),
                ("old_shows", shows(is_old)),
            ];
            Item::Record(fields.map(|(field, text)| (field.to_string(), ItemValue::Str(text))).to_vec())
        };
        self.ended.iter().chain(&self.running).enumerate().map(row).collect()
    }
}

/// What the sheet shows.
#[derive(Default)]
enum Shown {
    #[default]
    Nothing,
    Steps(OpenGroup),
    /// What works beside Claude.
    Tasks,
}

/// The sheet of one chat's page.
#[derive(Default)]
pub(crate) struct StepsSheet {
    shown: Shown,
    /// The height of the talk, as the lists' heights were written for last.
    room: Epx,
}

impl StepsSheet {
    pub(crate) fn is_open(&self) -> bool {
        !matches!(self.shown, Shown::Nothing)
    }

    /// Shows the steps of the group `number` of `chat`, the newest in view while
    /// one runs. A group of one step shows that one in full. `project`: the
    /// project's folder.
    ///
    /// Returns where a link to the file leads that the only step read, for the
    /// page to open: no sheet shows then.
    pub(crate) fn open_steps(&mut self, host: &mut Host<AppState>, chat: &Chat, project: &Path, number: usize) -> Option<String> {
        let mut group = OpenGroup { number, ended: Vec::new(), read_to: 0, running: Vec::new(), serial: chat.steps_serial(), opened: None };
        group.take(chat.steps(number, 0));
        let is_one: bool = group.ended.len() + group.running.len() == 1;
        let is_running: bool = !group.running.is_empty();
        self.shown = Shown::Steps(group);
        if is_one {
            return self.press(host, project, 0);
        }
        self.show(host, project);
        host.ui.set_scroll(NAMES.step_rows, PointEpx::ZERO);
        if is_running {
            self.show_newest(host);
        }
        host.focus(NAMES.step_rows);
        None
    }

    /// The step in the row `at` was pressed: shows it in full.
    ///
    /// Returns where a link to the file leads that the step read, in place of
    /// that: the page opens it, and the sheet closes.
    pub(crate) fn press(&mut self, host: &mut Host<AppState>, project: &Path, at: usize) -> Option<String> {
        let Shown::Steps(group) = &mut self.shown else { return None };
        let step: &Step = group.step(at)?;
        if let Some(file) = step.file_it_read().map(str::to_string) {
            self.close(host);
            return Some(file);
        }
        group.opened = Some(at);
        self.show(host, project);
        host.ui.set_scroll(NAMES.step_text, PointEpx::ZERO);
        host.focus(NAMES.step_text);
        None
    }

    /// Shows what works beside Claude.
    pub(crate) fn open_tasks(&mut self, host: &mut Host<AppState>, background: &Background) {
        self.shown = Shown::Tasks;
        StepsSheet::show_tasks(host, background);
        self.show_parts(host);
    }

    /// Back, from a step to all of its group, and from there to the chat.
    ///
    /// Returns false when no sheet shows.
    pub(crate) fn back(&mut self, host: &mut Host<AppState>, project: &Path) -> bool {
        if let Shown::Steps(group) = &mut self.shown
            && let Some(at) = group.opened.filter(|_| group.ended.len() + group.running.len() > 1)
        {
            group.opened = None;
            self.show(host, project);
            host.ui.scroll_to_key(NAMES.step_rows, &key_of(at));
            host.focus(host.ui.row_for_key(NAMES.step_rows, &key_of(at)).unwrap_or(NAMES.step_rows));
            return true;
        }
        let was_open: bool = self.is_open();
        self.close(host);
        was_open
    }

    /// Closes the sheet: the box to write in has the keyboard.
    pub(crate) fn close(&mut self, host: &mut Host<AppState>) {
        if self.is_open() {
            self.hide(host);
            host.focus(NAMES.prompt);
        }
    }

    /// Closes the sheet, and leaves the keyboard where it is.
    pub(crate) fn hide(&mut self, host: &mut Host<AppState>) {
        if !self.is_open() {
            return;
        }
        self.shown = Shown::Nothing;
        host.ui.set_visible(NAMES.sheet_layer, false);
        host.ui.set_checked(NAMES.agents, false);
        // Many rows, and a text that can be long: nothing of them is kept.
        host.ui.set_items(NAMES.steps, &[]).expect("no row has a key");
        host.ui.set_markdown(NAMES.step_text, "");
    }

    /// Shows what is new of the group: a step that ended, a second that passed.
    /// Call it in each frame. Does nothing while no steps show.
    pub(crate) fn follow(&mut self, host: &mut Host<AppState>, chat: &Chat, project: &Path) {
        let Shown::Steps(group) = &mut self.shown else { return };
        let serial: u64 = chat.steps_serial();
        if std::mem::replace(&mut group.serial, serial) == serial {
            return;
        }
        let now: Steps = chat.steps(group.number, group.read_to);
        if now.ended.is_empty() && now.running == group.running {
            return;
        }
        let is_at_end: bool = host.ui.scroll_of(NAMES.step_rows).y >= host.ui.scroll_range(NAMES.step_rows).y - Epx(2.0);
        let is_opened_new: bool = group.take(now);
        if group.opened.is_some() && !is_opened_new {
            return;
        }
        self.show(host, project);
        if is_at_end {
            self.show_newest(host);
        }
    }

    /// Scrolls the steps of the group to the newest.
    fn show_newest(&self, host: &mut Host<AppState>) {
        let Shown::Steps(group) = &self.shown else { return };
        let newest: usize = (group.ended.len() + group.running.len()).saturating_sub(1);
        host.ui.scroll_to_key(NAMES.step_rows, &key_of(newest));
    }

    /// Shows what works beside Claude, where that list shows.
    pub(crate) fn tasks_changed(&mut self, host: &mut Host<AppState>, background: &Background) {
        if matches!(self.shown, Shown::Tasks) {
            StepsSheet::show_tasks(host, background);
        }
    }

    fn show_tasks(host: &mut Host<AppState>, background: &Background) {
        let row = |(at, task): (usize, &Task)| {
            let what: &str = if task.what.trim().is_empty() { "At work" } else { task.what.trim() };
            // A task from before an update has no number, and nothing to stop it by.
            let stop_shows: &str = if task.id.is_empty() { "gone" } else { "visible" };
            let fields = [("id", format!("{at}/{}", task.id)), ("what", what.to_string()), ("about", about_task(task)), ("stop_shows", stop_shows.to_string()), ("stop_name", format!("Stop {what}"))];
            Item::Record(fields.map(|(field, text)| (field.to_string(), ItemValue::Str(text))).to_vec())
        };
        let rows: Vec<Item> = background.tasks.iter().enumerate().map(row).collect();
        host.ui.set_items(NAMES.tasks, &rows).expect("each task has a place of its own");
        host.ui.set_visible(NAMES.no_tasks, rows.is_empty());
        host.ui.set_text(NAMES.sheet_title, &background.in_words().unwrap_or_else(|| "Agents".to_string()));
    }

    /// Writes what shows of the group: one step, or all of them.
    fn show(&mut self, host: &mut Host<AppState>, project: &Path) {
        let Shown::Steps(group) = &self.shown else { return };
        let (title, time): (String, String) = match group.opened.and_then(|at| group.step(at)) {
            Some(step) => {
                host.ui.set_markdown(NAMES.step_text, &step.in_full(|address| whole_text(project, address)));
                (step.title(), step.end_and_time())
            }
            None => {
                host.ui.set_items(NAMES.steps, &group.rows()).expect("each step has a place of its own");
                (title_of(&StepGroup::of(&group.ended), group.running.len()), String::new())
            }
        };
        host.ui.set_text(NAMES.sheet_title, &title);
        host.ui.set_text(NAMES.sheet_time, &time);
        host.ui.set_visible(NAMES.sheet_time, !time.is_empty());
        self.show_parts(host);
    }

    /// Shows the part of the sheet that is filled, and no other.
    fn show_parts(&self, host: &mut Host<AppState>) {
        let (is_list, is_step, is_tasks): (bool, bool, bool) = match &self.shown {
            Shown::Steps(group) => (group.opened.is_none(), group.opened.is_some(), false),
            Shown::Tasks => (false, false, true),
            Shown::Nothing => (false, false, false),
        };
        let has_back: bool = is_step && matches!(&self.shown, Shown::Steps(group) if group.ended.len() + group.running.len() > 1);
        for (part, is_shown) in [(NAMES.sheet_layer, self.is_open()), (NAMES.step_rows, is_list), (NAMES.step_text, is_step), (NAMES.tasks_list, is_tasks), (NAMES.sheet_back, has_back)] {
            host.ui.set_visible(part, is_shown);
        }
        if !is_step {
            host.ui.set_visible(NAMES.sheet_time, false);
        }
        host.ui.set_checked(NAMES.agents, is_tasks);
    }

    /// Gives the sheet's lists the room there is: `talk`, the height of what was
    /// said, and `head`, that of the sheet's first line, in sizes as the file
    /// writes them. Call it after each layout, also while no sheet shows: the
    /// first frame of one has its size.
    ///
    /// Needed because each is as tall as what it holds (`height=hug`), and such a
    /// box takes its most height as a number.
    pub(crate) fn fit(&mut self, host: &mut Host<AppState>, talk: Epx, head: Epx) {
        let room: Epx = (talk - head.max(ONE_LINE_HEAD) - AROUND).max(Epx(40.0));
        if room == self.room {
            return;
        }
        self.room = room;
        for list in [NAMES.step_rows, NAMES.step_text, NAMES.tasks_list] {
            host.ui.runtime.set_prop(list, prop::MAX_HEIGHT, room);
        }
    }
}
