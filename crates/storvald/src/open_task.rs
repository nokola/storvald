//! A task that works beside Claude, in full in the sheet over its chat: what it
//! was started with and what it has written so far (docs/todo-claude.md/CL113).

use std::path::Path;
use std::time::{Duration, Instant};

use crate::agent::{Background, Task, TaskStart};
use crate::chat::clock_ms;
use crate::chat_text::{about_task, said_by_the_agent, worked_for};
use crate::cut_text::{FileEnd, Lines, WholeText, block, end_of_file, link_to_all, take_link_to_all};
use crate::end_in_view::EndInView;
use crate::steps::SHOWN_LINES;

/// Where the link over the last lines leads: to all of them, which are written to
/// a file of the session at a press (`OpenTask::keep_all`).
pub(crate) const ALL_IT_WROTE: &str = "task:all";

/// How long its file is left alone between two looks at it.
const LOOK_AFTER: Duration = Duration::from_millis(900);

/// The task that shows in full.
pub(crate) struct OpenTask {
    task: Task,
    /// What its first line says once it is over: how it ended, or how long it
    /// worked. `None` while it is at work.
    ended: Option<String>,
    /// How long its file was when it was read last. `None`: there was no file.
    bytes: Option<u64>,
    looked: Instant,
    /// Keeps the newest lines in view.
    pub(crate) end: EndInView,
}

impl OpenTask {
    /// `task` in full. `ended`: what its first line says of one that is over.
    pub(crate) fn new(task: Task, ended: Option<String>) -> OpenTask {
        let mut open = OpenTask { task, ended, bytes: None, looked: Instant::now(), end: EndInView::default() };
        open.bytes = open.bytes_now();
        open
    }

    pub(crate) fn is_at_work(&self) -> bool {
        self.ended.is_none()
    }

    fn output(&self) -> Option<&Path> {
        self.task.start.as_ref()?.output.as_deref()
    }

    fn bytes_now(&self) -> Option<u64> {
        self.output().and_then(|path| std::fs::metadata(path).ok()).map(|file| file.len())
    }

    /// Takes in what the agent says of its tasks now. One that is no longer among
    /// them is over, and stays open with all it wrote.
    ///
    /// Returns whether that changes what shows.
    pub(crate) fn take(&mut self, background: &Background) -> bool {
        match background.tasks.iter().find(|task| task.id == self.task.id) {
            Some(task) if *task != self.task => self.task = task.clone(),
            None if self.is_at_work() => {
                let time: String = worked_for(&self.task, clock_ms());
                self.ended = Some(if time.is_empty() { "Ended".to_string() } else { format!("Ended after {time}") });
                self.bytes = self.bytes_now();
            }
            _ => return false,
        }
        true
    }

    /// Whether it wrote more since this was asked last. Looks at its file once a
    /// second at most: call it in each frame.
    pub(crate) fn has_written_more(&mut self) -> bool {
        if !self.is_at_work() || self.looked.elapsed() < LOOK_AFTER {
            return false;
        }
        self.looked = Instant::now();
        let now: Option<u64> = self.bytes_now();
        std::mem::replace(&mut self.bytes, now) != now
    }

    pub(crate) fn title(&self) -> &str {
        what(&self.task)
    }

    /// Since when it works and how far it is, or that it is over.
    pub(crate) fn time(&self) -> String {
        self.ended.clone().unwrap_or_else(|| about_task(&self.task, clock_ms()))
    }

    /// All there is of it, in Markdown: its command and the last lines it wrote,
    /// or what a helper was asked.
    pub(crate) fn in_full(&self) -> String {
        let Some(start) = &self.task.start else { return "*Storvald did not keep what it was started with: it began before the last update.*".to_string() };
        if !self.task.is_command {
            return format!("{}\n\n*Its answer shows in the chat once it is done.*", said_by_the_agent(&start.asked));
        }
        let mut parts: Vec<String> = vec![command(start)];
        match self.output().map(|path| end_of_file(path, SHOWN_LINES)) {
            None => {}
            Some(None) => parts.push("*What it wrote is no longer on the disk.*".to_string()),
            Some(Some(FileEnd { text, .. })) if text.is_empty() => parts.push(if self.is_at_work() { "*It has written nothing yet.*" } else { "*It wrote nothing.*" }.to_string()),
            Some(Some(FileEnd { text, is_cut })) => {
                if is_cut {
                    parts.push(format!("The last lines. [Open all it wrote beside the chat]({ALL_IT_WROTE})"));
                }
                parts.push(block("", &text));
            }
        }
        parts.join("\n\n")
    }

    /// Writes all it has written so far to a file of the session `session`, whose
    /// folder is `folder`.
    ///
    /// Needed because its own file is outside the project, where no page opens it.
    ///
    /// Returns where a link to the file leads. `None` when there is nothing, or it
    /// cannot be written.
    pub(crate) fn keep_all(&self, folder: &Path, session: &str) -> Option<String> {
        let bytes: Vec<u8> = std::fs::read(self.output()?).ok()?;
        let (link, whole): (String, WholeText) = link_to_all(Lines::Output, &String::from_utf8_lossy(&bytes), &self.task.start.as_ref()?.asked, session, &self.task.id)?;
        whole.write(folder).ok()?;
        take_link_to_all(&link).1.map(|(_, address)| address.to_string())
    }
}

/// What `task` does, in the agent's words.
pub(crate) fn what(task: &Task) -> &str {
    Some(task.what.trim()).filter(|what| !what.is_empty()).unwrap_or("At work")
}

fn command(start: &TaskStart) -> String {
    block(if start.tool == "PowerShell" { "powershell" } else { "sh" }, &start.asked)
}
