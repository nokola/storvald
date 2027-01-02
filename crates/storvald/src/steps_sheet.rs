//! The sheet over a chat: the steps of a group, the tasks that work beside
//! Claude, or one of either in full (docs/todo-claude.md/CL108). It lies over what
//! was said, so nothing there moves. A list is at the talk's right, level with the
//! press that opened it, and the line pressed stays in view. One step or task in
//! full has a long text, and is large, in the middle. Picture: `sheetLayer` in
//! `ui/chat_page.gogo`.

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use turbodot::prelude::*;

use crate::AppState;
use crate::agent::{Background, Task, TaskEnd};
use crate::chat::{Chat, Steps, clock_ms};
use crate::chat_text::about_task;
use crate::cut_text::whole_text;
use crate::open_task::{OpenTask, what};
use crate::seconds_ticker::SecondsTicker;
use crate::steps::{Step, StepEnd, StepGroup, title_of};
use crate::ui::chat_page::NAMES;

/// What stays free of the talk over the sheet, and as much under it (`padding=`
/// in the page's file).
const AROUND: Epx = Epx(12.0);

/// The sheet's border, above and under what it holds.
const BORDERS: Epx = Epx(2.0);

/// How much of the talk's width a list takes, and its least and most width.
///
/// Needed so the line that was pressed can be read beside the list, in a narrow
/// chat too. In a very narrow one the list has the room there is.
const LIST_PART_OF_TALK: f32 = 0.55;
const LIST_WIDTH_AT_LEAST: Epx = Epx(420.0);
const LIST_WIDTH_AT_MOST: Epx = Epx(620.0);

/// The most width of one step or task in full.
const IN_FULL_WIDTH: Epx = Epx(860.0);

/// The height of the sheet's first line with a title of one line.
const ONE_LINE_HEAD: Epx = Epx(48.0);

/// The key of the row of the step at `at` in its group.
fn key_of(at: usize) -> ItemKey {
    ItemKey::from(at.to_string().as_str())
}

/// The key of the row of `task`, the one at `at` of those at work. Its place is
/// in it: a task from before an update has no number.
fn key_of_task(at: usize, task: &Task) -> String {
    format!("{at}/{}", task.id)
}

/// The task whose row has the key `key` (`key_of_task`).
pub(crate) fn task_of_row<'b>(background: &'b Background, key: &ItemKey) -> Option<&'b Task> {
    let ItemKey::Str(key) = key else { return None };
    background.tasks.get(key.split('/').next()?.parse::<usize>().ok()?)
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
        self.follow_tasks(&now.background, &now.task_ends);
        let Some(opened) = opened.filter(|_| self.opened.is_some_and(|at| at >= ended_before)) else { return false };
        // Two that run the same show the same.
        let new_ones = || self.ended.iter().chain(&self.running).enumerate().skip(ended_before);
        let running_first = new_ones().filter(|(at, _)| *at >= self.ended.len()).chain(new_ones().filter(|(at, _)| *at < self.ended.len()));
        self.opened = running_first.into_iter().find(|(_, step)| step.is_same_use_as(&opened)).map(|(at, _)| at);
        self.opened.and_then(|at| self.step(at)) != Some(&opened)
    }

    /// Takes in how the tasks do that its steps started.
    ///
    /// Returns whether a row shows something else now.
    fn follow_tasks(&mut self, background: &Background, ends: &HashMap<String, TaskEnd>) -> bool {
        let now_ms: u64 = clock_ms();
        let mut is_new: bool = false;
        for step in &mut self.ended {
            is_new |= step.follow_task(background, ends, now_ms);
        }
        is_new
    }

    /// Whether a task works on that one of its steps started.
    fn has_task_at_work(&self) -> bool {
        self.ended.iter().any(|step| step.end == StepEnd::Running)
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

/// The list the sheet shows, or that one of in full.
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
    /// The task that shows in full in place of the list: one of those at work, or
    /// one that a step of the group started.
    task: Option<OpenTask>,
    /// Wakes the window once a second while the time of a task shows, and the
    /// second it showed last. Nothing else does once Claude's turn is over.
    clock: Option<SecondsTicker>,
    second: u64,
    /// The most height of what the sheet holds under its first line, as written
    /// last.
    rows_room: Epx,
    /// The most width of a list in the talk as wide as it is.
    list_width: Epx,
    /// How far down the window the press was that opened the list.
    pressed_at: Epx,
    /// Where that list has its top when there is room, under `AROUND`. `None`
    /// until its first layout says how high it is.
    ///
    /// Kept from then on, so a list that grows while Claude works moves no row.
    list_top: Option<Epx>,
    /// Where the sheet's top is, as written last.
    top: Epx,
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
    pub(crate) fn open_steps(&mut self, host: &mut Host<AppState>, chat: &Chat, project: &Path, background: &Background, number: usize) -> Option<String> {
        self.place_at_press(host, NAMES.talk);
        let mut group = OpenGroup { number, ended: Vec::new(), read_to: 0, running: Vec::new(), serial: chat.steps_serial(), opened: None };
        group.take(chat.steps(number, 0));
        let is_one: bool = group.ended.len() + group.running.len() == 1;
        let is_running: bool = !group.running.is_empty();
        (self.shown, self.task) = (Shown::Steps(group), None);
        if is_one {
            return self.press(host, project, background, 0);
        }
        self.show(host, project);
        host.ui.set_scroll(NAMES.step_rows, PointEpx::ZERO);
        if is_running {
            self.show_newest(host);
        }
        host.focus(NAMES.step_rows);
        None
    }

    /// The step in the row `at` was pressed: shows it in full, or the task that it
    /// started. `background`: what works beside Claude.
    ///
    /// Returns where a link to the file leads that the step read, in place of
    /// that: the page opens it, and the sheet closes.
    pub(crate) fn press(&mut self, host: &mut Host<AppState>, project: &Path, background: &Background, at: usize) -> Option<String> {
        let Shown::Steps(group) = &mut self.shown else { return None };
        let step: &Step = group.step(at)?;
        if let Some(file) = step.file_it_read().map(str::to_string) {
            self.close(host);
            return Some(file);
        }
        let at_work: Option<&Task> = step.task.as_ref().and_then(|kept| background.tasks.iter().find(|task| task.id == kept.id));
        let task: Option<OpenTask> = at_work.map(|task| OpenTask::new(task.clone(), None)).or_else(|| Some(OpenTask::new(step.task_it_started()?, Some(step.end_and_time()))));
        group.opened = Some(at);
        if let Some(task) = task {
            self.show_in_full(host, task);
            return None;
        }
        self.show(host, project);
        host.ui.set_scroll(NAMES.step_text, PointEpx::ZERO);
        host.focus(NAMES.step_text);
        None
    }

    /// Shows what works beside Claude. `pressed`: the button that asked for it.
    pub(crate) fn open_tasks(&mut self, host: &mut Host<AppState>, background: &Background, pressed: NodeId) {
        self.place_at_press(host, pressed);
        self.list_tasks(host, background);
    }

    fn list_tasks(&mut self, host: &mut Host<AppState>, background: &Background) {
        (self.shown, self.task) = (Shown::Tasks, None);
        StepsSheet::show_tasks(host, background);
        self.show_parts(host);
    }

    /// The task `task` was pressed in the list: shows it in full.
    pub(crate) fn press_task(&mut self, host: &mut Host<AppState>, task: &Task) {
        self.show_in_full(host, OpenTask::new(task.clone(), None));
    }

    /// Shows `task` in place of the list, the newest it wrote in view.
    fn show_in_full(&mut self, host: &mut Host<AppState>, task: OpenTask) {
        self.task = Some(task);
        self.show_task(host, true);
        host.focus(NAMES.step_text);
    }

    /// The task that shows in full.
    pub(crate) fn open_task(&self) -> Option<&OpenTask> {
        self.task.as_ref()
    }

    /// Shows the task that is open, its newest lines in view until the person
    /// scrolls back. `has_news`: it wrote more, or works no longer.
    fn show_task(&mut self, host: &mut Host<AppState>, has_news: bool) {
        let Some(task) = &mut self.task else { return };
        if has_news {
            host.ui.set_markdown(NAMES.step_text, &task.in_full());
            host.ui.set_text(NAMES.sheet_title, task.title());
            host.ui.set_visible(NAMES.sheet_time, true);
        }
        host.ui.set_text(NAMES.sheet_time, &task.time());
        task.end.keep_of_new_text(host.ui, NAMES.step_text, has_news);
        if has_news {
            self.show_parts(host);
        }
    }

    /// The list that opens now has its middle level with the press on `pressed`:
    /// where the mouse is, or the middle of `pressed` when a key or a finger
    /// pressed it.
    fn place_at_press(&mut self, host: &Host<AppState>, pressed: NodeId) {
        let Some(pressed) = host.ui.layout().map(|layout| layout.rect(pressed)) else { return };
        self.pressed_at = host.device.mouse_at().filter(|at| pressed.contains(*at)).map_or(pressed.center().y, |at| at.y);
        self.list_top = None;
    }

    /// Back, from a step to all of its group or from a task to those at work now,
    /// and from there to the chat. `background`: what works beside Claude.
    ///
    /// Returns false when no sheet shows.
    pub(crate) fn back(&mut self, host: &mut Host<AppState>, project: &Path, background: &Background) -> bool {
        if self.task.take().is_some() && matches!(self.shown, Shown::Tasks) && !background.is_none() {
            self.list_tasks(host, background);
            host.focus(NAMES.prompt);
            return true;
        }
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
        (self.shown, self.task, self.clock) = (Shown::Nothing, None, None);
        host.ui.set_visible(NAMES.sheet_layer, false);
        host.ui.set_checked(NAMES.agents, false);
        // Many rows, and a text that can be long: nothing of them is kept.
        host.ui.set_items(NAMES.steps, &[]).expect("no row has a key");
        host.ui.set_markdown(NAMES.step_text, "");
    }

    /// Whether a second has passed since this was asked last. Has the window woken
    /// for the next one while the time of a task shows that is at work: one in
    /// full, one of `background`, or one that a step of the group started.
    fn is_new_second(&mut self, host: &Host<AppState>, background: &Background) -> bool {
        let shows_a_time: bool = match (&self.task, &self.shown) {
            (Some(task), _) => task.is_at_work(),
            (None, Shown::Nothing) => false,
            (None, Shown::Tasks) => !background.is_none(),
            (None, Shown::Steps(group)) => group.has_task_at_work(),
        };
        if shows_a_time != self.clock.is_some() {
            self.clock = shows_a_time.then(|| SecondsTicker::start(host.waker(), Instant::now()));
        }
        if let Some(clock) = &self.clock {
            clock.seen();
        }
        let second: u64 = clock_ms() / 1000;
        shows_a_time && std::mem::replace(&mut self.second, second) != second
    }

    /// Shows what is new: a step that ended, a second that passed, what the task
    /// that shows wrote since. Call it in each frame. `background`: what works
    /// beside Claude.
    pub(crate) fn follow(&mut self, host: &mut Host<AppState>, chat: &Chat, project: &Path, background: &Background) {
        let is_new_second: bool = self.is_new_second(host, background);
        if let Some(task) = &mut self.task {
            let has_news: bool = task.has_written_more();
            self.show_task(host, has_news);
        } else if is_new_second && matches!(self.shown, Shown::Tasks) {
            StepsSheet::show_tasks(host, background);
        }
        let Shown::Steps(group) = &mut self.shown else { return };
        let serial: u64 = chat.steps_serial();
        if std::mem::replace(&mut group.serial, serial) == serial && !is_new_second {
            return;
        }
        let now: Steps = chat.steps(group.number, group.read_to);
        let is_a_task_new: bool = group.follow_tasks(&now.background, &now.task_ends);
        if now.ended.is_empty() && now.running == group.running && !is_a_task_new {
            return;
        }
        let is_at_end: bool = host.ui.scroll_of(NAMES.step_rows).y >= host.ui.scroll_range(NAMES.step_rows).y - Epx(2.0);
        let is_opened_new: bool = group.take(now);
        if self.task.is_some() || (group.opened.is_some() && !is_opened_new) {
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

    /// Shows what works beside Claude now, where that list or one of them shows.
    pub(crate) fn tasks_changed(&mut self, host: &mut Host<AppState>, background: &Background) {
        if let Some(task) = &mut self.task {
            if task.take(background) {
                self.show_task(host, true);
            }
        } else if matches!(self.shown, Shown::Tasks) {
            StepsSheet::show_tasks(host, background);
        }
    }

    fn show_tasks(host: &mut Host<AppState>, background: &Background) {
        let row = |(at, task): (usize, &Task)| {
            let what: &str = what(task);
            // A task from before an update has no number, and nothing to stop it by.
            let stop_shows: &str = if task.id.is_empty() { "gone" } else { "visible" };
            let fields = [("id", key_of_task(at, task)), ("what", what.to_string()), ("about", about_task(task, clock_ms())), ("stop_shows", stop_shows.to_string()), ("stop_name", format!("Stop {what}"))];
            Item::Record(fields.map(|(field, text)| (field.to_string(), ItemValue::Str(text))).to_vec())
        };
        let rows: Vec<Item> = background.tasks.iter().enumerate().map(row).collect();
        host.ui.set_items(NAMES.tasks, &rows).expect("each task has a place of its own");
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

    /// Whether the sheet shows one step or task in full, and not a list.
    fn is_in_full(&self) -> bool {
        self.task.is_some() || matches!(&self.shown, Shown::Steps(group) if group.opened.is_some())
    }

    /// Writes which side of the talk the sheet is at, and how wide it is.
    fn place_sideways(&self, host: &mut Host<AppState>) {
        let (side, width): (prop::Halign, Epx) = if self.is_in_full() { (prop::Halign::Center, IN_FULL_WIDTH) } else { (prop::Halign::Right, self.list_width) };
        host.ui.runtime.set_prop(NAMES.sheet, prop::HALIGN, side);
        host.ui.runtime.set_prop(NAMES.sheet, prop::MAX_WIDTH, width);
    }

    /// Shows the part of the sheet that is filled, and no other.
    fn show_parts(&self, host: &mut Host<AppState>) {
        let is_in_full: bool = self.is_in_full();
        let (is_steps, is_tasks): (bool, bool) = (matches!(self.shown, Shown::Steps(_)), matches!(self.shown, Shown::Tasks));
        // The only step of its group opens with no list before it.
        let has_back: bool = is_in_full && !matches!(&self.shown, Shown::Steps(group) if group.ended.len() + group.running.len() == 1);
        for (part, is_shown) in [(NAMES.sheet_layer, self.is_open()), (NAMES.step_rows, is_steps && !is_in_full), (NAMES.step_text, is_in_full), (NAMES.tasks_list, is_tasks && !is_in_full), (NAMES.sheet_back, has_back)] {
            host.ui.set_visible(part, is_shown);
        }
        if !is_in_full {
            host.ui.set_visible(NAMES.sheet_time, false);
        }
        self.place_sideways(host);
        host.ui.set_checked(NAMES.agents, is_tasks);
    }

    /// Gives the sheet's lists the room there is in the talk, and the sheet its
    /// place. Call it after each layout, also while no sheet shows: the first
    /// frame of one has its size. `zoom`: the chat's, between the sizes of
    /// `layout` and those the page's file writes.
    ///
    /// Needed because each list is as tall as what it holds (`height=hug`), and
    /// such a box takes its most height as a number. How high the sheet is, and so
    /// where its middle is, only a layout says.
    pub(crate) fn fit(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>, zoom: f32) {
        let talk: RectEpx = layout.rect(NAMES.talk_area);
        let room: Epx = talk.h / zoom - AROUND * 2.0;
        let head: Epx = layout.rect(NAMES.sheet_head).h / zoom;
        let rows_room: Epx = (room - head.max(ONE_LINE_HEAD) - BORDERS).max(Epx(40.0));
        if rows_room != self.rows_room {
            self.rows_room = rows_room;
            for list in [NAMES.step_rows, NAMES.step_text, NAMES.tasks_list] {
                host.ui.runtime.set_prop(list, prop::MAX_HEIGHT, rows_room);
            }
        }
        let list_width: Epx = (talk.w / zoom * LIST_PART_OF_TALK).max(LIST_WIDTH_AT_LEAST).min(LIST_WIDTH_AT_MOST);
        if list_width != self.list_width {
            self.list_width = list_width;
            self.place_sideways(host);
        }
        if !self.is_open() {
            return;
        }
        let height: Epx = layout.rect(NAMES.sheet).h / zoom;
        let lowest: Epx = (room - height).max(Epx::ZERO);
        let wanted: Epx = if self.is_in_full() { lowest / 2.0 } else { *self.list_top.get_or_insert((self.pressed_at - talk.y) / zoom - AROUND - height / 2.0) };
        let top: Epx = wanted.min(lowest).max(Epx::ZERO);
        if top != self.top {
            self.top = top;
            host.ui.runtime.set_prop(NAMES.sheet, prop::MARGIN_TOP, top);
        }
    }
}
