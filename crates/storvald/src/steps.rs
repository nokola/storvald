//! The steps of Claude in a chat: each use of a tool as a person reads it, and
//! the one line that stands in the talk for all of them between two messages
//! (docs/todo-claude.md/CL108).
//!
//! A step is read from the Markdown that the chat's file keeps of it
//! (`chat_text::used`), so a chat from before there were groups has them too.

use crate::agent::{Background, KeptTask, Task, TaskEnd, TaskStart, ToolCall};
use crate::chat::{Author, Piece};
use crate::chat_text::{DIM, ToolOutcome, command_of, from_plain, in_use, plain, said_by_the_agent, start_of_command, take_time, time_spent, worked_for};
use crate::cut_text::{Lines, block, first_lines, take_link_to_all};
use crate::ui::chat_page::Bullet;

use std::collections::HashMap;
use std::path::Path;

/// How many lines of what a step wrote show over the chat. All of a longer text
/// opens in a pane beside it, where it can be searched.
pub(crate) const SHOWN_LINES: usize = 400;

/// The color of a line whose steps still run: the page's `$ink`, which has no
/// name in Markdown.
const INK: &str = "#E3E6EC";

/// The page's `$claude`: of an effect beside a command, and of its title.
pub(crate) const CLAUDE: [u8; 3] = [0xD9, 0x77, 0x57];

/// What a step does, by its tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Command,
    Read,
    Edit,
    Search,
    WebSearch,
    WebPage,
    Agent,
    /// A tool that Storvald has no words for.
    Other,
}

impl Sort {
    fn of(tool: &str) -> Sort {
        match tool {
            "Bash" | "PowerShell" => Sort::Command,
            "Read" | "NotebookRead" => Sort::Read,
            "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => Sort::Edit,
            "Grep" | "Glob" | "LS" => Sort::Search,
            "WebSearch" => Sort::WebSearch,
            "WebFetch" => Sort::WebPage,
            "Agent" | "Task" => Sort::Agent,
            _ => Sort::Other,
        }
    }

    /// The word a line starts with, for steps that run or that are over.
    fn verb(self, is_running: bool) -> &'static str {
        match (self, is_running) {
            (Sort::Command | Sort::Agent, true) => "Running",
            (Sort::Command | Sort::Agent, false) => "Ran",
            (Sort::Read | Sort::WebPage, true) => "Reading",
            (Sort::Read | Sort::WebPage, false) => "Read",
            (Sort::Edit, true) => "Editing",
            (Sort::Edit, false) => "Edited",
            (Sort::Search | Sort::WebSearch, true) => "Searching",
            (Sort::Search | Sort::WebSearch, false) => "Searched",
            (Sort::Other, true) => "Using",
            (Sort::Other, false) => "Used",
        }
    }
}

/// Whether `call` runs a command in a shell.
pub(crate) fn is_command(call: &ToolCall) -> bool {
    Sort::of(&call.name) == Sort::Command
}

/// How a step ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepEnd {
    Running,
    Worked,
    Failed,
    /// The turn was over before it was.
    Stopped,
    /// The person said no to it.
    Refused,
    /// An older Storvald did not keep how.
    #[default]
    NotKept,
}

impl From<TaskEnd> for StepEnd {
    fn from(end: TaskEnd) -> StepEnd {
        match end {
            TaskEnd::Worked => StepEnd::Worked,
            TaskEnd::Failed => StepEnd::Failed,
            TaskEnd::Stopped => StepEnd::Stopped,
        }
    }
}

impl StepEnd {
    /// What its line says of it, after a `:` there.
    fn words(self) -> &'static str {
        match self {
            StepEnd::Failed => "failed",
            StepEnd::Stopped => "stopped",
            StepEnd::Refused => "you said no",
            StepEnd::Running | StepEnd::Worked | StepEnd::NotKept => "",
        }
    }

    /// What the page shows before it. `None`: a list's plain bullet.
    pub fn bullet(self) -> Option<Bullet> {
        match self {
            StepEnd::Running => Some(Bullet::ToolRunning),
            StepEnd::Worked => Some(Bullet::ToolWorked),
            StepEnd::Failed | StepEnd::Stopped | StepEnd::Refused => Some(Bullet::ToolFailed),
            StepEnd::NotKept => None,
        }
    }

    /// `line` without the words at its end that say how the step ended, and how
    /// it did; `otherwise` where the line says nothing of it.
    fn take_from(line: &str, otherwise: StepEnd) -> (&str, StepEnd) {
        let said = [StepEnd::Failed, StepEnd::Stopped, StepEnd::Refused].into_iter().find_map(|end| Some((line.strip_suffix(end.words())?.strip_suffix(": ")?, end)));
        said.unwrap_or((line, otherwise))
    }
}

/// What a step wrote, when a file of the session has it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Wrote {
    /// Where a link to the file leads.
    address: String,
    lines: usize,
}

/// One use of a tool, as a person reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    sort: Sort,
    /// The tool's name: `Bash`.
    tool: String,
    /// What Claude says a command is for. What any other tool works with: a
    /// file with its line, words to look for.
    about: String,
    /// The command. Empty for a step that runs none.
    command: String,
    /// `command` is as it ran. Else an older Storvald kept it, on one line and
    /// cut.
    is_command_whole: bool,
    /// Where a link to the file leads that it read or changed.
    file: Option<String>,
    /// How many lines an edit added and deleted: `+12 −3`.
    changed: String,
    pub end: StepEnd,
    /// How long it ran: `34s`. Empty for less than a second.
    time: String,
    wrote: Option<Wrote>,
    /// What an older Storvald kept of what it wrote, in Markdown.
    body: String,
    /// What it started to work on beside the turn. The step itself was over at
    /// once then; `end` is that task's (`follow_task`).
    pub task: Option<KeptTask>,
}

impl Step {
    /// The step that `piece` of a chat's file is.
    ///
    /// Returns `None` for what anybody said, and for what Claude asked with the
    /// person's answer: that stays in the talk.
    pub fn of(piece: &Piece) -> Option<Step> {
        if piece.by != Author::Tool {
            return None;
        }
        let end: StepEnd = match piece.outcome {
            Some(ToolOutcome::Worked) => StepEnd::Worked,
            Some(ToolOutcome::Failed) => StepEnd::Failed,
            None => StepEnd::NotKept,
        };
        let mut step: Step = Step::read(&piece.text, end);
        // An answered question has no outcome, and neither has an old step: that
        // one starts with its tool's name, and ends with no bold answer.
        let first: &str = piece.text.lines().next().unwrap_or_default().trim_end();
        if piece.outcome.is_none() && (step.sort == Sort::Other || (step.sort != Sort::Command && first.ends_with('*'))) {
            return None;
        }
        if let Some(command) = &piece.command {
            (step.command, step.is_command_whole) = (command.clone(), true);
        }
        step.task = piece.task.clone();
        Some(step)
    }

    /// The step of a tool that has run for `seconds`; `None` for one that asks
    /// the person something (`chat_text::in_use`).
    pub fn running(call: &ToolCall, project: &Path, seconds: u64) -> Option<Step> {
        let mut step: Step = Step::read(&in_use(call, project, seconds)?, StepEnd::Running);
        (step.command, step.is_command_whole) = (command_of(call).to_string(), true);
        Some(step)
    }

    /// Reads `text`, as `chat_text::used` writes it: the tool and what it works
    /// with, how the command starts on a line of its own where Claude said what
    /// it is for, and a link to all it wrote.
    fn read(text: &str, end: StepEnd) -> Step {
        let (head, body): (&str, &str) = text.split_once("\n\n").unwrap_or((text, ""));
        let (head, wrote) = take_link_to_all(head);
        let (first, second): (&str, &str) = head.split_once('\n').unwrap_or((head, ""));
        let (first, time): (&str, &str) = take_time(first.trim_end());
        let (first, end): (&str, StepEnd) = StepEnd::take_from(first, end);
        let (tool, with): (&str, &str) = first.split_once(' ').unwrap_or((first, ""));
        let (tool, with): (String, &str) = (from_plain(tool), with.trim());
        let sort: Sort = Sort::of(&tool);
        let mut step = Step { sort, tool, about: String::new(), command: String::new(), is_command_whole: false, file: None, changed: String::new(), end, time: time.to_string(), wrote: wrote.map(|(lines, address)| Wrote { address: address.to_string(), lines }), body: body.to_string(), task: None };
        if let Some(title) = with.strip_prefix("**").and_then(|with| with.strip_suffix("**")) {
            step.about = from_plain(title);
            step.command = code_in(second.trim()).to_string();
        } else if sort == Sort::Command {
            step.command = code_in(with).to_string();
        } else {
            let (with, changed): (&str, &str) = if sort == Sort::Edit { take_changed(with) } else { (with, "") };
            step.changed = changed.to_string();
            let link: Option<(&str, &str)> = with.strip_prefix('[').and_then(|with| with.strip_suffix(">)")).and_then(|with| with.split_once("](<"));
            (step.about, step.file) = link.map_or_else(|| (from_plain(with), None), |(words, address)| (from_plain(words), Some(address.to_string())));
        }
        step
    }

    /// Whether `other` is this use of a tool, at another moment of it.
    ///
    /// Needed because a step has no number, and the line of a file it changed is
    /// known once it ended.
    pub fn is_same_use_as(&self, other: &Step) -> bool {
        (&self.tool, &self.command, self.file_name()) == (&other.tool, &other.command, other.file_name())
    }

    /// Where a link to the file leads that it read, and did nothing else with: a
    /// press on it opens that file.
    pub fn file_it_read(&self) -> Option<&str> {
        self.file.as_deref().filter(|_| self.sort == Sort::Read && self.wrote.is_none() && self.body.is_empty())
    }

    /// The name of the file it works with, without its folder and its line.
    fn file_name(&self) -> &str {
        let path: &str = self.about.rsplit_once(':').filter(|(_, line)| !line.is_empty() && line.bytes().all(|byte| byte.is_ascii_digit())).map_or(&self.about, |(path, _)| path);
        path.rsplit(['/', '\\']).next().unwrap_or_default()
    }

    /// What it does or did, in the words of a person: what Claude says a command
    /// is for, `Edited boss.rs +12 −3`.
    pub fn words(&self) -> String {
        let verb: &str = self.sort.verb(self.end == StepEnd::Running);
        let words: String = match self.sort {
            Sort::Command if self.is_untitled() => self.command.split_whitespace().collect::<Vec<_>>().join(" "),
            Sort::Command => self.about.clone(),
            Sort::Read | Sort::Edit => format!("{verb} {} {}", self.file_name(), self.changed),
            Sort::Search => format!("{verb} for {}", self.about),
            Sort::WebSearch => format!("{verb} the web for {}", self.about),
            Sort::WebPage => format!("{verb} {}", self.about),
            Sort::Agent => format!("Agent: {}", self.about),
            Sort::Other => format!("{} {}", self.tool, self.about),
        };
        words.trim().to_string()
    }

    /// Whether `words` are its command: Claude said nothing about it.
    pub fn is_untitled(&self) -> bool {
        self.sort == Sort::Command && self.about.is_empty()
    }

    /// `words` as Markdown: a command is code.
    fn markdown(&self) -> String {
        if self.is_untitled() { start_of_command(&self.command) } else { plain(&self.words()) }
    }

    /// What stands over all there is of it (`in_full`): its words, or the tool
    /// where those are the command, which comes first there.
    pub fn title(&self) -> String {
        if self.is_untitled() { self.tool.clone() } else { self.words() }
    }

    /// What stands under its words, dim: how the command starts, the file with
    /// its folder. May be empty.
    pub fn more_words(&self) -> String {
        match self.sort {
            Sort::Command if !self.about.is_empty() => self.command.split_whitespace().collect::<Vec<_>>().join(" "),
            Sort::Read | Sort::Edit if self.file_name() != self.about => self.about.clone(),
            _ => String::new(),
        }
    }

    /// Takes in how the task it started does, if it started one: whether that is
    /// among those at work (`background`) and how long it has worked by `now_ms`,
    /// or how it ended, where `ends` says it.
    ///
    /// Needed because Claude Code is done with such a use of a tool at once: a
    /// command that runs for an hour would show as one that worked.
    ///
    /// Returns whether another end or time shows now.
    pub fn follow_task(&mut self, background: &Background, ends: &HashMap<String, TaskEnd>, now_ms: u64) -> bool {
        let Some(kept) = &self.task else { return false };
        let (end, time): (StepEnd, String) = match background.tasks.iter().find(|task| task.id == kept.id) {
            Some(task) => (StepEnd::Running, worked_for(task, now_ms)),
            None => (ends.get(&kept.id).map_or(StepEnd::NotKept, |end| StepEnd::from(*end)), String::new()),
        };
        let is_new: bool = (end, &time) != (self.end, &self.time);
        (self.end, self.time) = (end, time);
        is_new
    }

    /// The task it started, with all that is known once it is not at work any
    /// more. `None` for a step that started none, or a helper.
    pub fn task_it_started(&self) -> Option<Task> {
        let KeptTask { id, output } = self.task.clone()?;
        output.as_ref()?;
        let start = TaskStart { tool: self.tool.clone(), asked: self.command.clone(), output };
        Some(Task { id, is_command: true, what: self.title(), start: Some(start), ..Task::default() })
    }

    /// Where it works when that is beside the turn, how it ended, when it did not
    /// work, and how long it ran: `failed · 34s`, `in the background · 2m 10s`.
    pub fn end_and_time(&self) -> String {
        [if self.task.is_some() { "in the background" } else { "" }, self.end.words(), &self.time].into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// All there is of it, in Markdown: the whole command, then what it wrote.
    /// `read` reads the file a link leads to.
    pub fn in_full(&self, read: impl FnOnce(&str) -> Option<String>) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.is_command_whole && !self.command.is_empty() {
            parts.push(block(if self.tool == "PowerShell" { "powershell" } else { "sh" }, &self.command));
        } else if !self.command.is_empty() {
            // No block with "Copy": several lines may stand on this one.
            parts.push(start_of_command(&self.command));
            if self.command.ends_with(" …") {
                parts.push("*Only the start of this command was kept.*".to_string());
            }
        } else if let Some(address) = &self.file {
            parts.push(format!("[{}](<{address}>)", plain(&self.about)));
        } else if !self.about.is_empty() {
            parts.push(plain(&self.about));
        }
        if let Some(wrote) = &self.wrote {
            match read(&wrote.address) {
                Some(text) => parts.extend(shown_of(wrote, &text)),
                None => parts.push("*What it wrote is no longer on the disk.*".to_string()),
            }
        } else if !self.body.is_empty() {
            parts.push(self.body.clone());
        } else if self.end == StepEnd::Running {
            parts.push("*Still running. What it writes shows once it is done.*".to_string());
        } else if self.sort == Sort::Command {
            parts.push("*It wrote nothing.*".to_string());
        }
        parts.join("\n\n")
    }
}

/// What shows of `text`, all that `wrote` leads to: its first lines, under a
/// link to all of them when there are more.
fn shown_of(wrote: &Wrote, text: &str) -> Vec<String> {
    let (shown, more, is_a_line_cut): (String, usize, bool) = first_lines(text, SHOWN_LINES);
    let link: Option<String> = (more > 0 || is_a_line_cut).then(|| format!("[Open all {} beside the chat](<{}>)", counted(wrote.lines, "line"), wrote.address));
    let shown: String = match Lines::in_file(&wrote.address) {
        Lines::Words => said_by_the_agent(&shown),
        lines => block(lines.tag(), &shown),
    };
    link.into_iter().chain([shown]).collect()
}

/// `count` things: `1 line`, `53 lines`.
pub(crate) fn counted(count: usize, thing: &str) -> String {
    if count == 1 { format!("1 {thing}") } else { format!("{count} {thing}s") }
}

/// The letters of `code`, which Markdown shows as code in a line.
fn code_in(code: &str) -> &str {
    let ticks: usize = code.len() - code.trim_start_matches('`').len();
    let Some(inside) = code.get(ticks..code.len().saturating_sub(ticks)) else { return code };
    // A room on both sides parts it from backticks of its own.
    inside.strip_prefix(' ').and_then(|inside| inside.strip_suffix(' ')).filter(|inside| inside.starts_with('`') || inside.ends_with('`')).unwrap_or(inside)
}

/// `with` without how many lines changed, at its end, and that: `+12 −3`.
fn take_changed(with: &str) -> (&str, &str) {
    let is_count = |word: &str| word.strip_prefix(['+', '−']).is_some_and(|count| !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit()));
    let mut end: usize = with.len();
    while let Some(at) = with[..end].rfind(' ').filter(|at| is_count(&with[at + 1..end])) {
        end = at;
    }
    (&with[..end], with[end..].trim_start())
}

/// The steps of one sort in a group.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OfSort {
    sort: Sort,
    count: usize,
    /// The files they work with, each once, or the tools Storvald has no words
    /// for. Empty for other sorts.
    names: Vec<String>,
}

impl OfSort {
    /// What they did: `ran 30 commands`. `verb`: `Sort::verb`'s.
    fn words(&self, verb: &str) -> String {
        let times: String = if self.count == 1 { String::new() } else { format!(" {} times", self.count) };
        match self.sort {
            Sort::Command => format!("{verb} {}", if self.count == 1 { "a command".to_string() } else { counted(self.count, "command") }),
            Sort::Agent => format!("{verb} {}", if self.count == 1 { "an agent".to_string() } else { counted(self.count, "agent") }),
            Sort::WebPage => format!("{verb} {}", if self.count == 1 { "a web page".to_string() } else { counted(self.count, "web page") }),
            Sort::Search => format!("{verb} the files{times}"),
            Sort::WebSearch => format!("{verb} the web{times}"),
            Sort::Read | Sort::Edit | Sort::Other => match self.names.as_slice() {
                [name] => format!("{verb} {name}"),
                names => format!("{verb} {}", counted(names.len(), if self.sort == Sort::Other { "tool" } else { "file" })),
            },
        }
    }
}

/// The steps between two messages, counted for the line that stands for them.
///
/// Needed so the chat holds no step: a day's talk has thousands, and a person
/// opens a few (`Chat::steps`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepGroup {
    /// In the order the first of each sort came.
    sorts: Vec<OfSort>,
    count: usize,
    failed: usize,
    stopped: usize,
    refused: usize,
    last_end: StepEnd,
    /// The step, while the group has no other.
    only: Option<Step>,
}

impl StepGroup {
    /// The group of `steps`.
    pub fn of<'a>(steps: impl IntoIterator<Item = &'a Step>) -> StepGroup {
        let mut group: StepGroup = StepGroup::default();
        steps.into_iter().for_each(|step| group.add(step));
        group
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn add(&mut self, step: &Step) {
        let at: usize = self.sorts.iter().position(|of| of.sort == step.sort).unwrap_or_else(|| {
            self.sorts.push(OfSort { sort: step.sort, count: 0, names: Vec::new() });
            self.sorts.len() - 1
        });
        let of: &mut OfSort = &mut self.sorts[at];
        of.count += 1;
        let name: Option<&str> = match step.sort {
            Sort::Read | Sort::Edit => Some(step.file_name()),
            Sort::Other => Some(&step.tool),
            _ => None,
        };
        if let Some(name) = name.filter(|name| !of.names.iter().any(|known| known == name)) {
            of.names.push(name.to_string());
        }
        match step.end {
            StepEnd::Failed => self.failed += 1,
            StepEnd::Stopped => self.stopped += 1,
            StepEnd::Refused => self.refused += 1,
            StepEnd::Running | StepEnd::Worked | StepEnd::NotKept => {}
        }
        self.only = (self.count == 0).then(|| step.clone());
        self.last_end = step.end;
        self.count += 1;
    }

    /// What its steps did, all together: `Read boss.rs, ran 30 commands`.
    fn sorts_in_words(&self, is_running: bool) -> String {
        let words = |(at, of): (usize, &OfSort)| {
            let verb: &str = of.sort.verb(is_running);
            of.words(&if at == 0 { verb.to_string() } else { verb.to_lowercase() })
        };
        self.sorts.iter().enumerate().map(words).collect::<Vec<_>>().join(", ")
    }

    /// How many did not work: ` · 2 failed`. Empty when all did.
    fn failed_in_words(&self) -> String {
        [(self.failed, "failed"), (self.stopped, "stopped"), (self.refused, "refused")].into_iter().filter(|(count, _)| *count > 0).map(|(count, how)| format!(" · {count} {how}")).collect()
    }
}

/// The title over the steps of a group, `ended` and `running` ones: `3 running ·
/// 5 done`, and once none runs what they did.
pub fn title_of(ended: &StepGroup, running: usize) -> String {
    if running == 0 {
        return format!("{}{}", ended.sorts_in_words(false), ended.failed_in_words());
    }
    let done: usize = ended.count - ended.failed - ended.stopped - ended.refused;
    let done: String = if done == 0 { String::new() } else { format!(" · {done} done") };
    format!("{running} running{done}{}", ended.failed_in_words())
}

/// The line in the talk for the group with the number `number`, in Markdown: an
/// item of a list, all of it a link (`group_at`). It says what runs now, the
/// longest for `seconds`, and with nothing `running` what the `ended` steps did.
///
/// Its dot is how the last one ended, and its words count those that failed.
/// Needed because a search that finds nothing fails too: a dot that is red for
/// one of thirty would be red nearly always.
///
/// `effect`: the title of the effect that plays beside a command that runs
/// (`command_effects`), in place of the ring.
pub fn line_of(ended: &StepGroup, running: &[Step], seconds: u64, number: usize, effect: Option<&str>) -> String {
    let (bullet, color, words): (Option<Bullet>, &str, String) = if running.is_empty() {
        let words: String = match &ended.only {
            Some(step) => {
                let end: String = step.end_and_time();
                format!("{}{}{end}", step.markdown(), if end.is_empty() { "" } else { " · " })
            }
            None => plain(&title_of(ended, 0)),
        };
        (ended.last_end.bullet(), DIM, words)
    } else {
        let words: String = match running {
            [step] => step.markdown(),
            steps => plain(&StepGroup::of(steps).sorts_in_words(true)),
        };
        let time: String = if seconds == 0 { String::new() } else { format!(" {}", time_spent(seconds)) };
        (Some(if effect.is_some() { Bullet::ToolEffect } else { Bullet::ToolRunning }), INK, format!("{words}{time}"))
    };
    let bullet: String = bullet.map_or_else(String::new, |bullet| format!("{bullet} "));
    let title: String = effect.filter(|_| !running.is_empty()).map_or_else(String::new, |title| {
        let [red, green, blue]: [u8; 3] = CLAUDE;
        format!("<span style='color:#{red:02X}{green:02X}{blue:02X}'>{}</span>  ", plain(title))
    });
    format!("- {bullet}{title}[<span style='color:{color}'>{words} ›</span>]({GROUP}{number})")
}

/// What the address of a group's line starts with.
const GROUP: &str = "steps:";

/// The number of the group whose line leads to `address`; `None` for a link to
/// something else.
pub fn group_at(address: &str) -> Option<usize> {
    address.strip_prefix(GROUP)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::ToolEnd;
    use crate::chat_text::used;
    use serde_json::{Value, json};

    fn call(tool: &str, input: Value) -> ToolCall {
        ToolCall { name: tool.to_string(), input }
    }

    /// The piece a chat keeps of a tool that ended after `seconds`.
    fn kept(call: &ToolCall, text: &str, result: Value, is_error: bool, seconds: u64) -> Piece {
        let end = ToolEnd { text: text.to_string(), is_error, result };
        Piece::of_tool(String::new(), used(call, &end, Path::new("game"), "s", "toolu_01abcdef", seconds))
    }

    fn old(text: &str) -> Piece {
        Piece::new(String::new(), Author::Tool, text.to_string())
    }

    fn step(piece: &Piece) -> Step {
        Step::of(piece).unwrap_or_else(|| panic!("a step: {}", piece.text))
    }

    /// Each tool's step says what it did, and what more there is to know: read
    /// back from the Markdown kept of it.
    ///
    /// Red when a mark of Markdown shows in the words, or a command's title, its
    /// time or its end is lost.
    #[test]
    fn a_step_is_read_from_the_line_kept_of_it() {
        let bash = |title: &str, command: &str| call("Bash", json!({ "command": command, "description": title }));
        let said = |piece: &Piece| {
            let step: Step = step(piece);
            [step.words(), step.more_words(), step.end_and_time()]
        };
        assert_eq!(said(&kept(&bash("Test [it] `now`", "cargo test\n  --all"), "ok", Value::Null, false, 34)), ["Test [it] `now`", "cargo test --all", "34s"]);
        assert_eq!(said(&kept(&bash("", "echo `date`"), "", Value::Null, true, 0)), ["echo `date`", "", "failed"]);
        assert_eq!(said(&kept(&bash("", "`date`"), "", Value::Null, false, 0)), ["`date`", "", ""]);
        assert_eq!(said(&kept(&bash("Push", "git push"), &format!("x {}", crate::agent::DENIED), Value::Null, true, 2)), ["Push", "git push", "you said no · 2s"]);
        let patch = json!({ "structuredPatch": [{ "oldStart": 3, "oldLines": 2, "newStart": 3, "newLines": 3, "lines": [" a", "-b_1", "+c", "+d"] }] });
        let edit: ToolCall = call("Edit", json!({ "file_path": "src/my_boss.rs" }));
        assert_eq!(said(&kept(&edit, "", patch, false, 0)), ["Edited my_boss.rs +2 −1", "src/my_boss.rs:4", ""]);
        assert_eq!(said(&kept(&call("Write", json!({ "file_path": "a.rs" })), "", json!({ "type": "create", "content": "a\nb" }), false, 0)), ["Edited a.rs +2", "", ""]);
        let read: Piece = kept(&call("Read", json!({ "file_path": "src/boss.rs", "offset": 12 })), "fn boss() {}", Value::Null, false, 0);
        assert_eq!(said(&read), ["Read boss.rs", "src/boss.rs:12", ""]);
        assert_eq!(step(&read).file_it_read(), Some("/src/boss.rs#L12"), "a press opens it");
        assert_eq!(said(&kept(&call("Grep", json!({ "pattern": "fn \\w+_boss" })), "a", Value::Null, false, 0)), ["Searched for fn \\w+_boss", "", ""]);
        assert_eq!(said(&kept(&call("mcp__docs__find", json!({ "query": "boss" })), "a", Value::Null, false, 0)), ["mcp__docs__find boss", "", ""]);
        // What older Storvalds kept.
        assert_eq!(said(&old("Bash `cargo test`\n\n```\nok\n```")), ["cargo test", "", ""]);
        assert_eq!(said(&old("Read [src/boss.rs](</src/boss.rs>)")), ["Read boss.rs", "src/boss.rs", ""]);
        // What Claude asked is no step, whatever its first word is.
        assert!(Step::of(&old("Which color? **Red**\n- Read it all? **Yes**")).is_none() && Step::of(&old("Read it all? **Yes**")).is_none());
        assert!(Step::of(&Piece::new(String::new(), Author::Claude, "Read `boss.rs`".to_string())).is_none());
    }

    /// A step shows its whole command and what it wrote. A long text shows its
    /// first lines, and a link to the rest.
    ///
    /// Red when a cut command can be run from there, or lines are left out with
    /// no word.
    #[test]
    fn a_step_shows_all_there_is_of_it() {
        let long: String = format!("cargo test {}", "--quiet ".repeat(30)).trim_end().to_string();
        let command: ToolCall = call("PowerShell", json!({ "command": long, "description": "Test" }));
        let mut piece: Piece = kept(&command, "one\ntwo\n", Value::Null, false, 0);
        let whole: String = piece.whole.take().expect("it wrote something").text;
        let asked_for = |address: &str| {
            assert_eq!(address, "/.storvald/sessions/s/said/Test-abcdef.txt");
            Some(whole.clone())
        };
        assert_eq!(step(&piece).in_full(asked_for), format!("```powershell\n{long}\n```\n\n```\none\ntwo\n```"));
        assert!(step(&piece).in_full(|_| None).ends_with("\n\n*What it wrote is no longer on the disk.*"));
        // As an older Storvald kept it: its start alone.
        piece.command = None;
        let shown: String = step(&piece).in_full(asked_for);
        assert!(shown.starts_with("`cargo test ") && shown.contains(" …`\n\n*Only the start of this command was kept.*\n\n"), "{shown}");
        let lines: String = (0..500).map(|line| format!("line {line}\n")).collect();
        let shown: String = step(&kept(&call("Bash", json!({ "command": "cargo test" })), &lines, Value::Null, false, 0)).in_full(|_| Some(lines.clone()));
        assert!(shown.contains("\n\n[Open all 500 lines beside the chat](</.storvald/sessions/s/said/cargo-test-abcdef.txt>)\n\n```\nline 0\n") && shown.ends_with("\nline 399\n```"), "{shown}");
        assert!(step(&kept(&call("Bash", json!({ "command": "true" })), " \n", Value::Null, false, 0)).in_full(|_| panic!("no file")).ends_with("*It wrote nothing.*"));
        // A change in its colors, and an agent's answer as it wrote it.
        let edit: Piece = kept(&call("Edit", json!({ "file_path": "a.rs" })), "", json!({ "structuredPatch": [{ "oldStart": 1, "oldLines": 1, "newStart": 1, "newLines": 1, "lines": ["-a", "+b"] }] }), false, 0);
        assert!(step(&edit).in_full(|_| Some(edit.whole.clone().expect("the change").text)).ends_with("```diff\n@@ -1,1 +1,1 @@\n-a\n+b\n```"));
        assert!(step(&kept(&call("Agent", json!({ "description": "Review" })), "**Fine**", Value::Null, false, 0)).in_full(|_| Some("**Fine**".to_string())).ends_with("\n\n**Fine**"));
        assert!(step(&old("Bash `a`\n\n```\nok\n```")).in_full(|_| panic!("no file")).ends_with("\n\n```\nok\n```"), "what an older one kept under its line");
    }

    /// The line of a group: what runs, then what all of them did.
    ///
    /// Red when it counts a file twice, or hides one that failed.
    #[test]
    fn a_groups_line_says_what_its_steps_do() {
        let bash = |command: &str, title: &str| call("Bash", json!({ "command": command, "description": title }));
        let read = |file: &str| call("Read", json!({ "file_path": file }));
        let running = |calls: &[ToolCall]| calls.iter().map(|call| Step::running(call, Path::new("game"), 34).expect("it asks nothing")).collect::<Vec<_>>();
        let ended = |calls: &[(ToolCall, bool)]| StepGroup::of(&calls.iter().map(|(call, is_error)| step(&kept(call, "", Value::Null, *is_error, 0))).collect::<Vec<_>>());
        let line = |ended: &StepGroup, running: &[Step]| {
            let line: String = line_of(ended, running, if running.is_empty() { 0 } else { 34 }, 7, None);
            assert!(line.ends_with(" ›</span>](steps:7)"), "{line}");
            let (bullet, words) = line.split_once("[<span style='color:").expect("a link");
            (bullet.to_string(), words.split_once("'>").expect("its color").1.trim_end_matches(" ›</span>](steps:7)").to_string())
        };
        let at = |bullet: &str, words: &str| (bullet.to_string(), words.to_string());
        let none: StepGroup = StepGroup::default();
        assert_eq!(line(&none, &running(&[bash("cargo test", "Run the tests")])), at("- [tool_running] ", "Run the tests 34s"));
        assert_eq!(line(&none, &running(&[bash("cargo test", "")])), at("- [tool_running] ", "`cargo test` 34s"));
        assert_eq!(line(&none, &running(&[bash("a", ""), bash("b", ""), read("a_1.rs")])), at("- [tool_running] ", "Running 2 commands, reading a\\_1.rs 34s"));
        let with_effect: String = line_of(&none, &running(&[bash("cargo test", "Run the tests")]), 34, 7, Some("LOAD \"*\",8,1"));
        assert_eq!(with_effect, "- [tool_effect] <span style='color:#D97757'>LOAD \"\\*\",8,1</span>  [<span style='color:#E3E6EC'>Run the tests 34s ›</span>](steps:7)");
        let one: StepGroup = ended(&[(bash("cargo test", "Run the tests"), true)]);
        assert_eq!(line(&one, &[]), at("- [tool_failed] ", "Run the tests · failed"));
        let many: StepGroup = ended(&[(read("a.rs"), false), (bash("a", ""), true), (read("b/a.rs"), false), (read("a.rs"), false), (bash("b", ""), false)]);
        assert_eq!(line(&many, &[]), at("- [tool_worked] ", "Read a.rs, ran 2 commands · 1 failed"), "its dot is how the last one ended");
        assert_eq!(title_of(&many, 3), "3 running · 4 done · 1 failed");
        assert_eq!(title_of(&none, 1), "1 running");
        assert_eq!((group_at("steps:7"), group_at("steps:x"), group_at("/src/boss.rs")), (Some(7), None, None));
    }
}
