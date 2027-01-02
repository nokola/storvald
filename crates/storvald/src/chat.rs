//! One chat with Claude Code inside Storvald: what was said, kept as it is
//! said in the session's folder (`chat.jsonl`), and the agent that answers.
//!
//! It goes on whether its page shows or not: the agent is heard on a thread
//! of its own, which writes what it says here and wakes the window. The page
//! (`chat_page`) shows what is new at its next frame.
//!
//! Its agent goes on while Storvald restarts for an update, when a keeper runs
//! it (`keeper`): the next window hears it again (`Chat::reattach`), with what
//! it did in its turn so far, and what this one noted of it (`ChatNote`).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::agent::{Agent, AgentEvent, Answer, Answerer, Background, ClaudeAgent, ContextUse, Hear, Heard, Model, Pick, Question, RemoteControl, RemoteNews, KeptTask, TaskEnd, TaskStart, ToolCall, ToolEnd};
use crate::cannot::cannot;
use crate::chat_pictures::in_markdown;
use crate::chat_text::{ToolLine, ToolOutcome, in_item, plain, said_by_the_agent, said_by_the_person, short_number, stopped, used};
use crate::claude_code::ProgramStart;
use crate::conversations::{LastAnswer, Talk, file_of, last_answer_in, talk_in};
use crate::cut_text::WholeText;
use crate::known_models::{KnownModels, Picked};
use crate::programs::Programs;
use crate::remote_control;
use turbodot::Waker;
use crate::sessions::{Session, sessions_of};
use crate::settings::write_whole;
use crate::side_rows::{ASKS, BUSY, IDLE};
use crate::command_effects::{EffectPicker, SHOWS_AFTER, ShownEffect};
use crate::steps::{Step, StepGroup, is_command, line_of};

/// The chat's file in its session's folder.
pub const FILE_NAME: &str = "chat.jsonl";

/// The file beside it with the messages no program has yet
/// (`Chat::keep_queued`): a list of `Message`. There is none, as a rule.
const QUEUED_FILE_NAME: &str = "queued.json";

/// Who a piece of a chat is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Author {
    /// The person.
    You,
    Claude,
    /// A tool Claude used: a step (`steps::Step`), or what it asked with the
    /// person's answer.
    Tool,
    /// Storvald itself: why a turn ended.
    Storvald,
}

/// One finished piece of a chat: a line of its file (docs/todo-claude.md/
/// CL28). What is still being written is not in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// When it was finished (`2026-12-18T22:14:05`).
    pub at: String,
    pub by: Author,
    /// The words as they were said; a tool's are Markdown (`chat_text::used`).
    pub text: String,
    /// The pictures the person sent with them: paths in the session's folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    /// How a tool's use ended. `None` for what anybody said, and for a tool's
    /// line of a Storvald that kept none: it shows a list's plain bullet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<ToolOutcome>,
    /// All of the command a tool ran: `text` has its start. `None` for a line of
    /// a Storvald that did not keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// What the use of a tool started to work on beside the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<KeptTask>,
    /// All a tool wrote, until it is written into a file of its own.
    #[serde(skip)]
    pub whole: Option<WholeText>,
}

impl Piece {
    /// Words alone, finished `at`.
    pub fn new(at: String, by: Author, text: String) -> Piece {
        Piece { at, by, text, pictures: Vec::new(), outcome: None, command: None, task: None, whole: None }
    }

    /// The use of a tool that ended `at`, as `line` tells it.
    pub fn of_tool(at: String, line: ToolLine) -> Piece {
        let ToolLine { text, outcome, whole, command } = line;
        Piece { outcome, whole, command, ..Piece::new(at, Author::Tool, text) }
    }
}

/// What the person says at once: words, pictures, or both.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "KeptMessage", into = "KeptMessage")]
pub struct Message {
    pub words: String,
    /// Paths in the session's folder (`chat_pictures`).
    pub pictures: Vec<String>,
}

impl Message {
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.pictures.is_empty()
    }

    /// What `messages` say one after another, as one.
    fn joined(messages: Vec<Message>) -> Message {
        let (words, pictures): (Vec<String>, Vec<Vec<String>>) = messages.into_iter().map(|message| (message.words, message.pictures)).unzip();
        Message { words: words.into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>().join("\n\n"), pictures: pictures.concat() }
    }
}

impl From<&str> for Message {
    fn from(words: &str) -> Message {
        Message { words: words.to_string(), pictures: Vec::new() }
    }
}

/// A message in a `ChatNote`. One of words alone is a text there, as a
/// Storvald without pictures wrote it: the note goes from one version to the
/// next over an update.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum KeptMessage {
    Words(String),
    Whole { words: String, pictures: Vec<String> },
}

impl From<KeptMessage> for Message {
    fn from(kept: KeptMessage) -> Message {
        match kept {
            KeptMessage::Words(words) => Message { words, pictures: Vec::new() },
            KeptMessage::Whole { words, pictures } => Message { words, pictures },
        }
    }
}

impl From<Message> for KeptMessage {
    fn from(Message { words, pictures }: Message) -> KeptMessage {
        if pictures.is_empty() { KeptMessage::Words(words) } else { KeptMessage::Whole { words, pictures } }
    }
}

/// Adds `piece`, which is no step, to `markdown`, whose last piece is `last`'s.
/// `folder` is the session's.
fn add_to(markdown: &mut String, last: &mut Option<Author>, piece: &Piece, folder: &Path) {
    let text: String = match piece.by {
        Author::You => said_by_the_person(&piece.text, &piece.pictures.iter().map(|path| in_markdown(folder, path)).collect::<Vec<_>>()),
        Author::Claude => said_by_the_agent(&piece.text),
        Author::Tool => in_item(&piece.text),
        Author::Storvald => format!("*{}*", plain(piece.text.trim())),
    };
    if text.trim().is_empty() {
        return;
    }
    begin(markdown, last, piece.by);
    markdown.push_str(&text);
}

/// Parts what `markdown` has from a piece of `by` that comes next.
fn begin(markdown: &mut String, last: &mut Option<Author>, by: Author) {
    if !markdown.is_empty() {
        markdown.push_str(between(*last, by));
    }
    *last = Some(by);
}

/// What parts a piece of `by` from one of `last` before it. A group of steps and
/// a question with its answer are one list, with no room between them.
fn between(last: Option<Author>, by: Author) -> &'static str {
    if by == Author::Tool && last == Some(Author::Tool) { "\n" } else { "\n\n" }
}

/// The pieces in `file`, what a chat's file holds, each with the bytes of its
/// line. A line that is no piece is passed over: a crash can tear the last one.
fn pieces_at(file: &[u8]) -> impl Iterator<Item = (Piece, Range<u64>)> + '_ {
    let mut end: u64 = 0;
    file.split_inclusive(|byte| *byte == b'\n').filter_map(move |line| {
        let start: u64 = end;
        end += line.len() as u64;
        Some((serde_json::from_slice(line).ok()?, start..end))
    })
}

/// The pieces in `text`, a chat's file.
pub fn pieces_in(text: &str) -> Vec<Piece> {
    pieces_at(text.as_bytes()).map(|(piece, _)| piece).collect()
}

/// The steps of a group, from the last look at them on (`Chat::steps`).
#[derive(Debug, Default, PartialEq)]
pub struct Steps {
    /// Those that ended, in the order they did.
    pub ended: Vec<Step>,
    /// Where in the chat's file the next one would start.
    pub read_to: u64,
    /// Those that run now.
    pub running: Vec<Step>,
    /// What works beside the turn now, and how the tasks before ended: a step may
    /// have started one (`Step::follow_task`).
    pub background: Arc<Background>,
    pub task_ends: HashMap<String, TaskEnd>,
}

/// What Claude does now, for the line under a chat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    /// It waits for the person, or asks them something.
    #[default]
    Nothing,
    /// Its program starts, while a message waits for it.
    Starting,
    Thinking { since: Instant },
    Writing { since: Instant },
    /// It uses tools, whose line shows (`Look::in_use`): since the first of them
    /// that still runs began.
    Uses { since: Instant },
    /// It sums the conversation up.
    Compacting { since: Instant },
    /// The person pressed Stop, and the turn is not over yet.
    Stopping { since: Instant },
}

impl Doing {
    /// Since when it goes on, for the time beside its words, or in the lines of
    /// the tools. After a restart: since this window hears it, but for tools.
    ///
    /// Returns `None` where the line says no time.
    pub fn since(&self) -> Option<Instant> {
        match self {
            Doing::Nothing | Doing::Starting => None,
            Doing::Thinking { since } | Doing::Writing { since } | Doing::Uses { since } | Doing::Compacting { since } | Doing::Stopping { since } => Some(*since),
        }
    }
}

/// The words that have Claude Code sum a chat up.
const COMPACT: &str = "/compact";

/// What a chat says whose conversation Claude Code deleted.
const FORGOT: &str = "Claude Code does not have this conversation any more. It starts a new one, and does not know what is above.";

/// What a chat says whose start, or all of it, was held elsewhere and is not
/// shown.
const SAID_BEFORE: &str = "What was said before this is in Claude Code. Claude knows it.";

/// How much later than a chat's last piece Claude Code's own file may be
/// written with nothing new in it, in seconds: it adds lines of its own after
/// a turn.
const WRITTEN_AFTER: i64 = 10;

/// What answers in a chat (`Chat::start`).
pub struct ChatStart {
    pub start: ProgramStart,
    /// The person gave the session no name, so Claude Code names it after what
    /// is said first.
    pub is_nameless: bool,
}

/// What the person asked of the agent itself: another model, Remote Control.
type AskOfAgent = Box<dyn FnOnce(&mut dyn Agent) + Send>;

/// A tool Claude uses, until it ends.
struct ToolInUse {
    /// The agent's number for it.
    id: String,
    call: ToolCall,
    /// When it began to run, for the time in its line. One that the person was
    /// asked about runs once they said yes (`Chat::answer`).
    since: Instant,
    /// `since` by the clock, in ms since 1970: a window after a restart reads it
    /// (`ChatNote::began`).
    began_ms: u64,
}

/// What a chat is now.
#[derive(Default)]
struct State {
    /// Its file was read.
    is_loaded: bool,
    /// Its last finished piece.
    newest: Option<Piece>,
    /// What Claude said in this turn, and Storvald of it, that no page took yet
    /// (`take_unheard`).
    unheard: Vec<String>,
    /// All of it as Markdown, the words that still arrive too. Only ever
    /// grows: a page keeps how much of it it has.
    markdown: String,
    last: Option<Author>,
    /// Where in `markdown` the words that still arrive start.
    arriving: Option<usize>,
    /// The person said something in it before: Claude Code has the
    /// conversation and goes on with it.
    has_begun: bool,
    /// It runs. Dropped, its program ends.
    agent: Option<Box<dyn Agent>>,
    /// A thread starts its program (`Chat::start`).
    is_starting: bool,
    /// What was asked of the agent meanwhile, for when it is there.
    due: Vec<AskOfAgent>,
    /// What was to be said to a program that could not start, or that ended
    /// with Storvald before it was said, until the page has it
    /// (`Chat::given_back`).
    given_back: Message,
    /// The file of an earlier Storvald's queued messages was read.
    is_queued_file_read: bool,
    /// What that file holds now (`Chat::keep_queued`).
    kept_queued: Vec<Message>,
    /// Counts the programs this chat had: what one that was let go of still
    /// says is not heard.
    program: u32,
    is_working: bool,
    /// The person pressed Stop, and the turn is not over yet.
    is_stopping: bool,
    doing: Doing,
    /// Where the steps of each group are in the chat's file, by the group's
    /// number (`Chat::steps`): the newest may still grow (`group`).
    groups: Vec<Range<u64>>,
    /// The steps since anybody said something: nothing more can come to a group
    /// once it is in `markdown`.
    group: StepGroup,
    /// The tools in use, in the order Claude began them, and the line of the
    /// group they belong to: what shows after `markdown` (`Chat::write_in_use`).
    uses: Vec<ToolInUse>,
    in_use: Option<Arc<str>>,
    /// What `seconds_in_use` was as `in_use` was written.
    seconds_written: u64,
    /// Counts how often `in_use` was written (`Chat::steps_serial`).
    steps_serial: u64,
    /// The effect beside a command that runs, whose title is in `in_use`.
    effects: EffectPicker,
    /// A page that plays effects shows the chat (`Chat::set_has_effects`).
    has_effects: bool,
    /// When the tools began that a window before a restart saw running, by their
    /// ids (`ChatNote::began`).
    began_before: BTreeMap<String, u64>,
    questions: VecDeque<Question>,
    /// What the person said while Claude was at work: said once its turn is
    /// over.
    queued: Vec<Message>,
    /// What was said to this program last.
    said: Message,
    /// The name Claude Code gave it.
    name: Option<String>,
    /// Claude Code's id of the conversation its program holds, as said last.
    conversation: Option<String>,
    /// The person gave it none: Claude Code names it after the next words.
    is_nameless: bool,
    /// A page shows it.
    has_page: bool,
    /// The words of a reply heard again after a restart (`Heard::Again`)
    /// that has not ended yet: they show once all of it was heard again.
    unfinished: String,
    /// The questions of this turn the person answered: Claude Code asked them
    /// in lines a restart hears again.
    answered: Vec<String>,
    /// The note kept last (`Agent::keep_note`).
    noted: Option<serde_json::Value>,
    /// Who answers, or answered last while its program does not run. Shared
    /// with each look at it: the page asks once a frame.
    answerer: Option<Arc<Answerer>>,
    context: Option<ContextUse>,
    /// The program that runs has no list of models: it is an older one.
    has_no_models: bool,
    /// What was picked before the last pick, until the agent took that one.
    picked_before: Option<Picked>,
    background: Arc<Background>,
    /// What tasks of this turn were started with, by their ids, until the agent
    /// lists them among those at work.
    starts: Vec<(String, TaskStart)>,
    /// How the tasks ended that did since this chat's program runs, by their ids.
    task_ends: HashMap<String, TaskEnd>,
    remote_control: RemoteControl,
    /// Why its program could not start, or what the person asked of Claude
    /// Code itself could not be: Remote Control, another model. "" when
    /// nothing went wrong.
    trouble: String,
}

impl State {
    /// Claude thinks: since now, or for as long as it did already.
    ///
    /// Needed because the agent says so again and again, and the time beside
    /// "Thinking" would start anew at each.
    fn thinks(&mut self) {
        if !matches!(self.doing, Doing::Thinking { .. }) {
            self.doing = Doing::Thinking { since: Instant::now() };
        }
    }

    /// Claude writes, as `thinks` has it: each word that comes says so.
    fn writes(&mut self) {
        if !matches!(self.doing, Doing::Writing { .. }) {
            self.doing = Doing::Writing { since: Instant::now() };
        }
    }

    /// Claude uses the tools that run, or thinks when none does. One that asks
    /// the person something is no work of Claude's.
    fn uses_tools_or_thinks(&mut self) {
        match self.uses.iter().find(|tool| tool.call.asked().is_empty()) {
            Some(tool) => self.doing = Doing::Uses { since: tool.since },
            None => self.thinks(),
        }
    }

    /// Claude began to use a tool, `call`, with the number `id`.
    fn begins_tool(&mut self, id: String, call: ToolCall) {
        let (now, now_ms): (Instant, u64) = (Instant::now(), clock_ms());
        // A clock that was set back since says nothing of use.
        let began_ms: u64 = self.began_before.remove(&id).filter(|began| *began <= now_ms).unwrap_or(now_ms);
        let since: Instant = now.checked_sub(Duration::from_millis(now_ms - began_ms)).unwrap_or(now);
        self.uses.push(ToolInUse { id, call, since, began_ms });
        self.uses_tools_or_thinks();
    }

    /// The person answered a question about `call`: its tool runs from now on.
    ///
    /// Needed so its line says how long a command took, and not how long the
    /// person was away.
    fn runs_from_now(&mut self, call: &ToolCall) {
        let Some(tool) = self.uses.iter_mut().find(|tool| tool.call == *call) else { return };
        (tool.since, tool.began_ms) = (Instant::now(), clock_ms());
        if matches!(self.doing, Doing::Uses { .. }) {
            self.uses_tools_or_thinks();
        }
    }

    /// The use of a tool ended with `end`: what it started to work on beside the
    /// turn knows its command from now on.
    ///
    /// Returns that task, for the line of the tool's use.
    fn notes_start(&mut self, call: &ToolCall, end: &ToolEnd) -> Option<KeptTask> {
        let (id, start): (String, TaskStart) = TaskStart::of(call, end)?;
        let kept = KeptTask { id: id.clone(), output: start.output.clone() };
        match self.background.tasks.iter().position(|task| task.id == id) {
            Some(at) => Arc::make_mut(&mut self.background).tasks[at].start = Some(start),
            None => self.starts.push((id, start)),
        }
        Some(kept)
    }

    /// How long `tool` has run, in whole seconds. 0 while the person is asked
    /// whether it may.
    fn seconds_of(&self, tool: &ToolInUse) -> u64 {
        if self.questions.iter().any(|question| question.call == tool.call) { 0 } else { tool.since.elapsed().as_secs() }
    }

    /// The seconds the line of the tools that run says: how long the longest has.
    fn seconds_in_use(&self) -> u64 {
        self.uses.iter().map(|tool| self.seconds_of(tool)).max().unwrap_or_default()
    }

    /// Has an effect play beside the command that has run longest, once that is a
    /// while, and none while no command does.
    ///
    /// Returns whether another effect shows than before.
    fn follow_effect(&mut self) -> bool {
        let is_asked_about = |tool: &ToolInUse| self.questions.iter().any(|question| question.call == tool.call);
        let since: Option<Instant> = self.uses.iter().filter(|tool| is_command(&tool.call) && !is_asked_about(tool)).map(|tool| tool.since).min();
        self.effects.follow(since.filter(|since| self.has_effects && since.elapsed() >= SHOWS_AFTER), Instant::now())
    }

    /// The steps that run, as a person reads them.
    fn running(&self, project: &Path) -> Vec<Step> {
        self.uses.iter().filter_map(|tool| Step::running(&tool.call, project, self.seconds_of(tool))).collect()
    }

    /// Takes in `piece`, whose line in the chat's file is at `bytes`: a step
    /// joins the group of those before it, anything else stands under them.
    /// `folder`: the session's.
    fn take_in(&mut self, piece: &Piece, bytes: Range<u64>, folder: &Path) {
        let Some(step) = Step::of(piece) else {
            self.end_group();
            add_to(&mut self.markdown, &mut self.last, piece, folder);
            return;
        };
        match self.groups.last_mut().filter(|_| !self.group.is_empty()) {
            // The steps before it could not be written there.
            Some(group) if group.is_empty() => *group = bytes,
            Some(group) => group.end = group.end.max(bytes.end),
            None => self.groups.push(bytes),
        }
        self.group.add(&step);
    }

    /// Says in the chat that what was said last is not in `file`: `why`.
    fn say_not_kept(&mut self, file: &Path, why: &std::io::Error) {
        begin(&mut self.markdown, &mut self.last, Author::Storvald);
        self.markdown.push_str(&format!("*{}*", plain(&cannot(format!("save this message in `{}`", file.display()), why))));
    }

    /// The number of the group that the next step belongs to.
    fn number_of_group(&self) -> usize {
        if self.group.is_empty() { self.groups.len() } else { self.groups.len() - 1 }
    }

    /// Puts the line of the group into what was said: other words come next.
    ///
    /// Needed then and not before, because `markdown` only grows, and the line
    /// changes with each step.
    fn end_group(&mut self) {
        if self.group.is_empty() {
            return;
        }
        let line: String = line_of(&self.group, &[], 0, self.number_of_group(), None);
        self.group = StepGroup::default();
        begin(&mut self.markdown, &mut self.last, Author::Tool);
        self.markdown.push_str(&line);
    }

    /// Its program runs, or is about to.
    fn is_running(&self) -> bool {
        self.agent.is_some() || self.is_starting
    }

    /// Asks `ask` of the agent: now, or once its program has started.
    ///
    /// Returns false when no program runs, and nothing was asked.
    fn ask_agent(&mut self, ask: impl FnOnce(&mut dyn Agent) + Send + 'static) -> bool {
        match &mut self.agent {
            Some(agent) => ask(&mut **agent),
            None if self.is_starting => self.due.push(Box::new(ask)),
            None => return false,
        }
        true
    }

    /// Takes in what the agent says of itself. `models`: what every chat knows
    /// of them.
    fn hear_about_itself(&mut self, event: AgentEvent, models: &KnownModels) {
        match event {
            AgentEvent::AnswersAs(answerer) => self.answerer = Some(Arc::new(answerer)),
            AgentEvent::Context(context) => {
                if let (Some(answerer), Some(room)) = (&self.answerer, context.room) {
                    models.take_room(&answerer.model, room);
                }
                self.context = Some(context);
            }
            AgentEvent::ContextNow(tokens) => {
                if let Some(context) = &mut self.context {
                    context.tokens = tokens;
                }
            }
            AgentEvent::Models(offered) => {
                self.has_no_models = offered.is_empty();
                if !offered.is_empty() {
                    models.take(offered);
                }
            }
            AgentEvent::Background(mut background) => {
                // What was heard of a task before stays with it.
                for task in &mut background.tasks {
                    match self.background.tasks.iter().find(|known| known.id == task.id) {
                        Some(known) => (task.since, task.began_ms, task.uses, task.last_tool, task.start) = (known.since.clone(), known.began_ms, known.uses, known.last_tool.clone(), known.start.clone()),
                        None => {
                            task.began_ms = clock_ms();
                            task.since = jiff::ZonedDateTime::now().strftime("%H:%M").to_string();
                            task.start = self.starts.iter().position(|(id, _)| *id == task.id).map(|at| self.starts.swap_remove(at).1);
                        }
                    }
                }
                self.background = Arc::new(background);
            }
            AgentEvent::TaskDid { id, uses, last_tool } => {
                if let Some(task) = Arc::make_mut(&mut self.background).tasks.iter_mut().find(|task| task.id == id) {
                    (task.uses, task.last_tool) = (uses, last_tool);
                }
            }
            AgentEvent::TaskEnded { id, end } => drop(self.task_ends.insert(id, end)),
            AgentEvent::StopTaskFailed(why) => self.trouble = cannot("stop the agent", why),
            AgentEvent::RemoteControl(news) => self.remote_control.hear(news),
            AgentEvent::RemoteControlFailed(why) if self.remote_control == RemoteControl::Connecting => {
                self.remote_control = RemoteControl::Off;
                self.trouble = cannot("turn on Remote Control", why);
            }
            _ => {}
        }
    }

    /// Its program does not start: `why`.
    fn give_up_start(&mut self, why: String) {
        self.let_go();
        self.trouble = why;
        self.give_back_queued();
    }

    /// Has the page put what is queued back into its box, after what waits for
    /// that already.
    fn give_back_queued(&mut self) {
        let given_back: Vec<Message> = std::iter::once(std::mem::take(&mut self.given_back)).chain(std::mem::take(&mut self.queued)).collect();
        self.given_back = Message::joined(given_back);
    }

    /// Lets go of its program, which ends, or does not start any more, and
    /// what it had at work with it.
    fn let_go(&mut self) {
        (self.agent, self.is_starting) = (None, false);
        self.due.clear();
        (self.background, self.remote_control, self.has_no_models) = (Arc::default(), RemoteControl::Off, false);
    }
}

/// What a chat keeps for a window after a restart, beside its agent's own
/// lines: what those do not say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct ChatNote {
    is_working: bool,
    is_stopping: bool,
    /// Under the name it had before: another version of Storvald reads it.
    #[serde(rename = "waiting")]
    queued: Vec<Message>,
    said: Message,
    is_nameless: bool,
    name: Option<String>,
    answered: Vec<String>,
    // Left out while there is nothing to say: a Storvald from before them
    // reads the note too.
    #[serde(default, skip_serializing_if = "Background::is_none")]
    background: Background,
    #[serde(default, skip_serializing_if = "RemoteControl::is_off")]
    remote_control: RemoteControl,
    /// When each tool that runs began (`ToolInUse::began_ms`), by its id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    began: BTreeMap<String, u64>,
}

/// What a page shows of a chat, from the last look on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// The Markdown that came since.
    pub more: String,
    /// The line of the steps since the last words, in Markdown, with what parts
    /// it from those: what shows after them until the next `in_use` takes its
    /// place. `None` with no step since.
    pub in_use: Option<Arc<str>>,
    /// What plays beside a command in that line.
    pub effect: Option<ShownEffect>,
    pub is_working: bool,
    pub doing: Doing,
    /// What it asks first, and how many more it asks.
    pub question: Option<Question>,
    pub more_questions: usize,
    /// What the person said that waits for Claude's turn to end.
    pub queued: Vec<Message>,
    /// Its program runs, or is about to.
    pub is_running: bool,
    /// Which model answers, and how full its memory of the chat is. While its
    /// program does not run: which one answered last, or the one picked since.
    /// `None` when nobody answered yet, and in a new program's first second.
    pub answerer: Option<Arc<Answerer>>,
    pub context: Option<ContextUse>,
    /// What Claude has at work beside its turn, and whether the chat goes on
    /// elsewhere too.
    pub background: Arc<Background>,
    pub remote_control: RemoteControl,
    /// Why its program could not start, or what the person asked of Claude
    /// Code itself could not be: Remote Control, another model. "" when
    /// nothing went wrong.
    pub trouble: String,
}

/// One chat: a session of a project.
pub struct Chat {
    /// The project's folder.
    pub project: PathBuf,
    /// The session's folder's name.
    pub session: String,
    file: PathBuf,
    claude_folder: Option<PathBuf>,
    models: Arc<KnownModels>,
    state: Mutex<State>,
    waker: Waker,
}

impl Chat {
    /// The chat whose file is `file`, of the session `session` of the project
    /// in `project`. Reads nothing yet (`load`). `claude_folder`: where Claude
    /// Code keeps what was said in it elsewhere; `None`: not looked at.
    /// `models`: what every chat knows of the models. `waker` has the window
    /// draw a frame.
    pub fn new(project: &Path, session: &str, file: PathBuf, claude_folder: Option<PathBuf>, models: Arc<KnownModels>, waker: Waker) -> Arc<Chat> {
        Arc::new(Chat { project: project.to_path_buf(), session: session.to_string(), file, claude_folder, models, state: Mutex::new(State::default()), waker })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The session's folder.
    pub fn folder(&self) -> &Path {
        self.file.parent().unwrap_or(&self.project)
    }

    /// What its agent's program is known by (`Programs::start_piped`).
    pub fn keeper_key(&self) -> String {
        format!("chat:{}|{}", self.project.display(), self.session)
    }

    /// What hears its agent's program number `program`.
    fn hearer(self: &Arc<Self>, program: u32) -> Hear {
        // Weak: the program ends once nobody keeps the chat.
        let chat: Weak<Chat> = Arc::downgrade(self);
        Box::new(move |event, heard| {
            if let Some(chat) = chat.upgrade() {
                chat.hear(program, event, heard);
            }
        })
    }

    /// Whether Remote Control is on in it, or connects.
    pub fn has_remote_control(&self) -> bool {
        !self.state().remote_control.is_off()
    }

    /// Whether its program starts, or connects to be reached by Remote Control.
    pub(crate) fn is_connecting(&self) -> bool {
        let state = self.state();
        state.is_starting || state.remote_control == RemoteControl::Connecting
    }

    /// Hears again the agent an earlier window started, when a keeper ran it
    /// on while Storvald restarted: what it did in its turn so far, then what
    /// it does. Reads its file first.
    ///
    /// Returns whether it did: false when no keeper runs it.
    ///
    /// WARNING: reads the disk, and waits for the keeper: call it on a thread.
    pub fn reattach(self: &Arc<Self>, programs: &Arc<dyn Programs>) -> bool {
        self.load();
        let mut state = self.state();
        if state.is_running() {
            return true;
        }
        state.program += 1;
        self.go_on(&mut state, programs)
    }

    /// Hears again the agent a keeper ran on, as program number
    /// `state.program`, and says to it what is queued.
    ///
    /// Returns false when no keeper runs it.
    fn go_on(self: &Arc<Self>, state: &mut State, programs: &Arc<dyn Programs>) -> bool {
        let Some((agent, note)) = ClaudeAgent::attach(programs, &self.keeper_key(), self.hearer(state.program)) else { return false };
        let note: ChatNote = serde_json::from_value(note).unwrap_or_default();
        (state.is_working, state.is_stopping, state.said, state.is_nameless, state.answered) = (note.is_working, note.is_stopping, note.said, note.is_nameless, note.answered);
        (state.background, state.remote_control) = (Arc::new(note.background), note.remote_control);
        state.began_before = note.began;
        if matches!(state.remote_control, RemoteControl::On(_) | RemoteControl::Reconnecting(_)) {
            // The window before may be of a Storvald that did not keep it.
            remote_control::note(self.folder(), true);
        }
        state.name = note.name.or(state.name.take());
        // After a lost connection this chat has them still: each is said once.
        let of_the_note: Vec<Message> = note.queued.into_iter().filter(|message| !state.queued.contains(message)).collect();
        state.queued.splice(0..0, of_the_note);
        if state.is_working {
            let since: Instant = Instant::now();
            state.doing = if state.is_stopping { Doing::Stopping { since } } else { Doing::Thinking { since } };
        }
        self.take_agent(state, agent);
        true
    }

    /// Has `agent`, whose program runs now, answer in this chat: what was
    /// asked of it and said to it meanwhile goes to it. Wakes the window.
    fn take_agent(&self, state: &mut State, mut agent: ClaudeAgent) {
        agent.tell_about_itself();
        agent.list_models();
        for ask in std::mem::take(&mut state.due) {
            ask(&mut agent);
        }
        state.agent = Some(Box::new(agent));
        state.is_starting = false;
        self.say_queued(state);
        // The note was kept with the program before, when it was.
        state.noted = None;
        self.keep_note(state);
        self.waker.wake();
    }

    /// Writes the messages no program has yet to their file in the session's
    /// folder, and deletes the file once there is none. Does nothing when the
    /// file has them.
    ///
    /// Needed because the box is empty as soon as a message is sent, while
    /// Claude's program can take seconds to start: a Storvald that ended
    /// meanwhile lost the message.
    ///
    /// Gotcha: with a program, only what the page has not taken back is
    /// written. What waits for the end of Claude's turn is in the note then
    /// (`keep_note`), and the window after a restart would say it twice.
    fn keep_queued(&self, state: &mut State) {
        let queued: &[Message] = if state.agent.is_none() { &state.queued } else { &[] };
        let unsaid: Vec<Message> = std::iter::once(&state.given_back).chain(queued).filter(|message| !message.is_empty()).cloned().collect();
        // A session that was deleted gets no folder again for them.
        if unsaid == state.kept_queued || !self.folder().is_dir() {
            return;
        }
        let file: PathBuf = self.folder().join(QUEUED_FILE_NAME);
        let is_kept: bool = if unsaid.is_empty() { std::fs::remove_file(&file).is_ok() || !file.exists() } else { write_whole(&file, &unsaid).is_ok() };
        // Not kept: the disk is full, or another program holds the file. The
        // next change tries again.
        if is_kept {
            state.kept_queued = unsaid;
        }
    }

    /// Takes the messages an earlier Storvald kept (`keep_queued`), at the
    /// first call, for the page to put back into its box. They are not said by
    /// themselves: the person may have thought again.
    fn bring_queued_back(&self, state: &mut State) {
        if std::mem::replace(&mut state.is_queued_file_read, true) {
            return;
        }
        let Ok(text) = std::fs::read(self.folder().join(QUEUED_FILE_NAME)) else { return };
        // An error: the file is no list of messages, and goes with the next one.
        state.kept_queued = serde_json::from_slice(&text).unwrap_or_default();
        state.given_back = Message::joined(state.kept_queued.clone());
    }

    /// Storvald ends, and its agents' programs with it (`do_programs_end`), or
    /// a keeper runs those on for the next window.
    ///
    /// Needed so what Claude does not have yet waits for that window: in the
    /// file (`keep_queued`), or in the note of a program that runs on.
    ///
    /// A program that is still starting does not start any more: Claude would
    /// get the message, and the next window would have it in the box too.
    pub(crate) fn quit(&self, do_programs_end: bool) {
        let mut state = self.state();
        if do_programs_end || state.agent.is_none() {
            state.let_go();
        }
        self.keep_queued(&mut state);
    }

    /// Keeps what a window after a restart needs to know of this chat, when
    /// it changed.
    fn keep_note(&self, state: &mut State) {
        self.keep_queued(state);
        let note: ChatNote = ChatNote { is_working: state.is_working, is_stopping: state.is_stopping, queued: state.queued.clone(), said: state.said.clone(), is_nameless: state.is_nameless, name: state.name.clone(), answered: state.answered.clone(), background: Background::clone(&state.background), remote_control: state.remote_control.clone(), began: state.uses.iter().map(|tool| (tool.id.clone(), tool.began_ms)).collect() };
        let Ok(note) = serde_json::to_value(note) else { return };
        if state.noted.as_ref() == Some(&note) {
            return;
        }
        if let Some(agent) = &mut state.agent {
            agent.keep_note(note.clone());
        }
        state.noted = Some(note);
    }

    /// All that was said, as Markdown: read from its file at the first call,
    /// and what was said in it elsewhere since.
    ///
    /// WARNING: reads the disk: call it on a thread.
    pub fn load(&self) -> String {
        let mut state = self.state();
        if !state.is_loaded {
            state.is_loaded = true;
            self.bring_queued_back(&mut state);
            for (piece, bytes) in pieces_at(&std::fs::read(&self.file).unwrap_or_default()) {
                state.has_begun |= piece.by == Author::You;
                state.take_in(&piece, bytes, self.folder());
                state.newest = Some(piece);
            }
            let conversation: Option<PathBuf> = self.conversation();
            self.catch_up(&mut state, conversation.as_deref());
            self.recall(&mut state, conversation.as_deref());
            // Said before the file was read.
            self.say_queued(&mut state);
        } else if state.agent.is_none() {
            let conversation: Option<PathBuf> = self.conversation();
            self.catch_up(&mut state, conversation.as_deref());
            self.recall(&mut state, conversation.as_deref());
        }
        self.write_in_use(&mut state);
        state.markdown.clone()
    }

    /// Claude Code's own file of the chat's conversation, when it keeps one.
    fn conversation(&self) -> Option<PathBuf> {
        let claude_folder: &Path = self.claude_folder.as_deref()?;
        let session: Session = sessions_of(&self.project).into_iter().find(|session| session.folder == self.session)?;
        file_of(claude_folder, &self.project, session.conversation()?)
    }

    /// Takes who answered last and how full Claude's memory of the chat was
    /// then, from `conversation`, and what the person picked since: a chat
    /// whose program does not run says that too.
    fn recall(&self, state: &mut State, conversation: Option<&Path>) {
        if state.agent.is_some() {
            return;
        }
        if let Some(LastAnswer { answerer, tokens }) = conversation.and_then(last_answer_in) {
            (state.answerer, state.context) = (Some(Arc::new(answerer)), tokens.map(|tokens| ContextUse { tokens, room: None }));
        }
        self.show_picked(state, &Picked::read(self.folder()));
    }

    /// Has the chat say what was `picked`, before Claude Code does, and how
    /// full that model's memory would be.
    fn show_picked(&self, state: &mut State, picked: &Picked) {
        let model: Option<Model> = picked.model.as_deref().and_then(|id| self.models.by_id(id));
        let before: Option<&Answerer> = state.answerer.as_deref();
        let Some(name) = model.as_ref().map(|model| model.model.clone()).or_else(|| Some(before?.model.clone())) else { return };
        let effort: Option<String> = picked.effort.clone().or_else(|| before?.effort.clone()).filter(|effort| model.as_ref().is_none_or(|model| model.efforts.contains(effort)));
        if let Some(context) = &mut state.context {
            context.room = self.models.room_of(&name);
        }
        state.answerer = Some(Arc::new(Answerer { model: name, effort }));
    }

    /// The models there are, those of the last program that said it; `None`
    /// before one did. Empty when this one has no such list.
    pub fn models(&self) -> Option<Vec<Model>> {
        let models: Vec<Model> = self.models.all();
        (!models.is_empty() || self.state().has_no_models).then_some(models)
    }

    /// Has `pick` answer from the next words on, in this session: now, and at
    /// each later start of its program.
    ///
    /// Returns why it could not be kept, in the OS's words.
    pub fn pick(&self, pick: &Pick) -> Result<(), String> {
        let mut state = self.state();
        let before: Picked = Picked::read(self.folder());
        let mut picked: Picked = before.clone();
        match pick {
            Pick::Model(id) => {
                let can_think_so = |effort: &String| self.models.by_id(id).is_none_or(|model| model.efforts.contains(effort));
                (picked.model, picked.effort) = (Some(id.clone()), before.effort.clone().filter(can_think_so));
            }
            Pick::Effort(effort) => picked.effort = Some(effort.clone()),
        }
        state.trouble.clear();
        self.show_picked(&mut state, &picked);
        let asked: Pick = pick.clone();
        if state.ask_agent(move |agent| agent.pick(&asked)) {
            state.picked_before = Some(before);
        }
        picked.write(self.folder())
    }

    /// Has Claude sum the chat up, which makes room in its memory: now, or
    /// once its turn is over. Its program must run (`start`).
    pub fn compact(&self) {
        self.say(COMPACT);
    }

    /// Adds what was said in the chat's conversation elsewhere since its last
    /// piece: in another editor, in a terminal. All of it for a conversation
    /// that was never open here.
    ///
    /// Gotcha: Claude Code's file is in a form of its own, which may change
    /// (`conversations`). When none of it can be read, the chat says where the
    /// talk is, and goes on.
    fn catch_up(&self, state: &mut State, conversation: Option<&Path>) {
        let Some(file) = conversation else { return };
        state.has_begun = true;
        let newest: Option<Piece> = state.newest.clone();
        let is_up_to_date: bool = newest.as_ref().is_some_and(|newest| {
            let written: Option<i64> = std::fs::metadata(file).and_then(|is| is.modified()).ok().and_then(|at| jiff::Timestamp::try_from(at).ok()).map(|at| at.as_second());
            let said: Option<i64> = newest.at.parse::<jiff::civil::DateTime>().ok().and_then(|at| at.to_zoned_datetime(jiff::tz::TimeZone::system()).ok()).map(|at| at.timestamp().as_second());
            written.zip(said).is_some_and(|(written, said)| written <= said + WRITTEN_AFTER)
        });
        if is_up_to_date {
            return;
        }
        let talk: Option<Talk> = talk_in(file, &self.project, &self.session);
        match newest {
            None => {
                if talk.as_ref().is_none_or(|talk| talk.is_cut) {
                    self.keep(state, Author::Storvald, SAID_BEFORE.to_string());
                }
                talk.iter().flat_map(|talk| &talk.pieces).for_each(|piece| self.add(state, piece));
            }
            // A piece is as old here as it is there, or a moment younger: the
            // last one may be in both.
            Some(newest) => talk.iter().flat_map(|talk| &talk.pieces).filter(|piece| piece.at > newest.at && (piece.by, &piece.text) != (newest.by, &newest.text)).for_each(|piece| self.add(state, piece)),
        }
    }

    /// What there is beyond the first `shown` bytes of its Markdown, and what
    /// Claude does now.
    pub fn look(&self, shown: usize) -> Look {
        let mut state = self.state();
        // The line of the tools that run says every new second, and the title of
        // the effect beside it.
        if state.follow_effect() || state.seconds_written != state.seconds_in_use() {
            self.write_in_use(&mut state);
        }
        let doing: Doing = if state.is_working && state.questions.is_empty() {
            state.doing.clone()
        } else if state.is_starting && !state.queued.is_empty() {
            Doing::Starting
        } else {
            Doing::Nothing
        };
        Look {
            more: state.markdown.get(shown..).unwrap_or_default().to_string(),
            in_use: state.in_use.clone(),
            effect: state.effects.shown().copied(),
            is_working: state.is_working,
            doing,
            question: state.questions.front().cloned(),
            more_questions: state.questions.len().saturating_sub(1),
            queued: state.queued.clone(),
            is_running: state.is_running(),
            answerer: state.answerer.clone(),
            context: state.context,
            background: state.background.clone(),
            remote_control: state.remote_control.clone(),
            trouble: state.trouble.clone(),
        }
    }

    /// Another number after each step that began or ended, and each second that
    /// one runs.
    ///
    /// Needed so a page that shows the steps of a group asks for them (`steps`)
    /// only when they may be new, and not in every frame.
    pub fn steps_serial(&self) -> u64 {
        self.state().steps_serial
    }

    /// The steps of the group with the number `group`: those the chat's file has
    /// from the byte `read_to` on (0 for all), and those that run.
    ///
    /// They are read from the file at each call: the chat keeps none
    /// (`StepGroup`). A step that could not be written there is missing.
    ///
    /// WARNING: reads the disk when a step ended since. Call it only for a group
    /// that shows.
    pub fn steps(&self, group: usize, read_to: u64) -> Steps {
        let (bytes, now): (Range<u64>, Steps) = {
            let state = self.state();
            let running: Vec<Step> = if group == state.number_of_group() { state.running(&self.project) } else { Vec::new() };
            (state.groups.get(group).cloned().unwrap_or_default(), Steps { ended: Vec::new(), read_to, running, background: state.background.clone(), task_ends: state.task_ends.clone() })
        };
        let bytes: Range<u64> = bytes.start.max(read_to)..bytes.end;
        if bytes.is_empty() {
            return now;
        }
        // An error: the file is gone, and its steps with it.
        let lines: Vec<u8> = read_part(&self.file, &bytes).unwrap_or_default();
        Steps { ended: pieces_at(&lines).filter_map(|(piece, _)| Step::of(&piece)).collect(), read_to: bytes.end, ..now }
    }

    /// What Claude said since the person said something, and why it stopped, in
    /// Markdown: each piece once, when all of it is there.
    ///
    /// Needed by a screen reader, which says it as it comes.
    pub fn take_unheard(&self) -> Vec<String> {
        std::mem::take(&mut self.state().unheard)
    }

    /// Whether its agent's program runs, or is about to.
    pub fn is_running(&self) -> bool {
        self.state().is_running()
    }

    /// The words and pictures the person said to a program that then could not
    /// start, or in a Storvald that ended before Claude had them: the page puts
    /// them back into its box. Empty when there are none.
    ///
    /// They stay here, and in their file, until the page has them
    /// (`forget_given_back`).
    pub fn given_back(&self) -> Message {
        self.state().given_back.clone()
    }

    /// The page has `message`, which `given_back` returned, and kept its words
    /// itself.
    pub fn forget_given_back(&self, message: &Message) {
        let mut state = self.state();
        // Other words were given back since: the page takes them too.
        if state.given_back != *message {
            return;
        }
        state.given_back = Message::default();
        self.keep_queued(&mut state);
    }

    /// Whether the person said something in it before. False until its file
    /// was read.
    pub fn has_begun(&self) -> bool {
        self.state().has_begun
    }

    /// The name Claude Code gave it, since Storvald started it.
    pub fn name(&self) -> Option<String> {
        self.state().name.clone()
    }

    /// Claude Code's id of the conversation its program holds, when `known`
    /// lacks it: the person began the chat anew (`/clear`).
    ///
    /// Needed because Claude Code gives a new id then. A session that does not
    /// keep it shows twice in "Working on", and its next program goes on with
    /// the conversation from before `/clear`.
    ///
    /// Returns `None` too until its program began a turn.
    pub fn conversation_not_among(&self, known: &[String]) -> Option<String> {
        self.state().conversation.as_ref().filter(|id| !known.contains(id)).cloned()
    }

    /// What its row in the side pane says, while its program runs: Claude
    /// Code's own words for a session in a terminal, and `asks` while the
    /// person is to answer.
    pub fn status(&self) -> Option<&'static str> {
        let state = self.state();
        state.is_running().then(|| {
            if !state.questions.is_empty() {
                ASKS
            } else if state.is_working || state.background.agents() > 0 || (state.is_starting && !state.queued.is_empty()) {
                BUSY
            } else {
                IDLE
            }
        })
    }

    /// Has the program `find` finds (`claude_code::session_in_chat`) answer in
    /// this chat. Returns at once: a thread finds it and starts it, and what is
    /// said meanwhile is said once it runs. Does nothing when it runs already.
    ///
    /// When it cannot start, the chat says why (`Look::trouble`) and gives back
    /// what was said meanwhile (`given_back`).
    ///
    /// One that a keeper runs on goes on in its place (`reattach`): the person
    /// may write in the first moment after a restart. A second one would end
    /// both.
    ///
    /// Needed on a thread because a start asks another program where the
    /// conversation is open, a fifth of a second, and the first one waits
    /// until the keeper runs: seconds in a Storvald that runs live.
    pub fn start(self: &Arc<Self>, programs: &Arc<dyn Programs>, find: impl FnOnce(&Chat) -> Result<ChatStart, String> + Send + 'static) {
        let Some(number) = self.begin_start() else { return };
        let (chat, programs): (Arc<Chat>, Arc<dyn Programs>) = (self.clone(), programs.clone());
        let thread = std::thread::Builder::new().name("storvald-chat-start".to_string()).spawn(move || chat.start_program(&programs, number, find));
        if let Err(why) = thread {
            self.state().give_up_start(why.to_string());
        }
    }

    /// As `start`, on this thread: returns once its program runs, or could not
    /// start.
    pub(crate) fn start_here(self: &Arc<Self>, programs: &Arc<dyn Programs>, find: impl FnOnce(&Chat) -> Result<ChatStart, String>) {
        if let Some(number) = self.begin_start() {
            self.start_program(programs, number, find);
        }
    }

    /// Returns the number of the program that is to start; `None` when one runs.
    fn begin_start(&self) -> Option<u32> {
        let mut state = self.state();
        if state.is_running() {
            return None;
        }
        state.program += 1;
        state.is_starting = true;
        state.trouble.clear();
        Some(state.program)
    }

    /// What `start` does on its thread, for the program number `number`.
    fn start_program(self: &Arc<Self>, programs: &Arc<dyn Programs>, number: u32, find: impl FnOnce(&Chat) -> Result<ChatStart, String>) {
        // Held until the agent is in its place: a program that ends at once is
        // heard after that. `None`: the program was let go of meanwhile.
        let starting = || Some(self.state()).filter(|state| state.is_starting && state.program == number);
        if programs.kept().iter().any(|run| run.key == self.keeper_key()) {
            self.load();
            let Some(mut state) = starting() else { return };
            if self.go_on(&mut state, programs) {
                return;
            }
        }
        let found: Result<ChatStart, String> = find(self).and_then(|found| programs.get_ready().map(|()| found));
        let Some(mut state) = starting() else { return };
        match found {
            Ok(ChatStart { start, is_nameless }) => {
                state.is_nameless = is_nameless;
                // As the person left it, whatever this start is for.
                if state.remote_control.is_off() && remote_control::is_left_on(self.folder()) {
                    state.remote_control = RemoteControl::Connecting;
                    state.due.push(Box::new(|agent| agent.set_remote_control(true)));
                }
                let agent: ClaudeAgent = ClaudeAgent::start(programs, &self.keeper_key(), start, self.hearer(number));
                self.take_agent(&mut state, agent);
            }
            Err(why) => {
                state.give_up_start(why);
                self.waker.wake();
            }
        }
    }

    /// Says `message`, the person's, to Claude: now, once its turn is over, or
    /// once its program has started. Its program must run (`start`).
    pub fn say(&self, message: impl Into<Message>) {
        let mut state = self.state();
        self.bring_queued_back(&mut state);
        state.queued.push(message.into());
        self.say_queued(&mut state);
        self.keep_note(&mut state);
    }

    /// Takes back `message`, the one queued at `at`, and deletes its pictures.
    /// Does nothing once it was said (`take_queued`).
    pub fn remove_queued(&self, at: usize, message: &Message) {
        if self.take_queued(at, message) {
            for picture in &message.pictures {
                let _ = std::fs::remove_file(self.folder().join(picture));
            }
        }
    }

    /// Takes back `message`, the one queued at `at`, for the person to change.
    /// Its pictures stay on the disk.
    ///
    /// Both are asked for: the turn can end, and all that is queued be said,
    /// between the look at it (`Look::queued`) and the press.
    ///
    /// Returns false, and takes nothing, once it was said.
    pub fn take_queued(&self, at: usize, message: &Message) -> bool {
        let mut state = self.state();
        let is_queued: bool = state.queued.get(at) == Some(message);
        if is_queued {
            state.queued.remove(at);
            self.keep_note(&mut state);
        }
        is_queued
    }

    /// Says what is queued, all of it at once, when Claude waits for the person.
    fn say_queued(&self, state: &mut State) {
        if state.is_working || !state.is_loaded || state.queued.is_empty() || state.agent.is_none() {
            return;
        }
        let said: Message = Message::joined(std::mem::take(&mut state.queued));
        self.add(state, &Piece { pictures: said.pictures.clone(), ..Piece::new(now(), Author::You, said.words.clone()) });
        let mut pictures: Vec<Vec<u8>> = Vec::new();
        for path in &said.pictures {
            match std::fs::read(self.folder().join(path)) {
                Ok(bytes) => pictures.push(bytes),
                Err(why) => self.keep(state, Author::Storvald, format!("Claude did not get {path}: {why}")),
            }
        }
        (state.has_begun, state.is_working) = (true, true);
        state.doing = Doing::Thinking { since: Instant::now() };
        // A picture alone gives no name, and neither does a command of Claude
        // Code (`/compact`): the next words do.
        let is_named_now: bool = state.is_nameless && !said.words.is_empty() && !said.words.starts_with('/');
        state.is_nameless &= !is_named_now;
        if let Some(agent) = &mut state.agent {
            agent.say(&said.words, &pictures);
            if is_named_now {
                agent.name_after(&said.words);
            }
        }
        state.said = said;
    }

    /// Answers the question with the number `id`, when it still stands.
    pub fn answer(&self, id: &str, answer: &Answer) {
        let mut state = self.state();
        let Some(at) = state.questions.iter().position(|question| question.id == id) else { return };
        if let Some(question) = state.questions.remove(at)
            && let Some(agent) = &mut state.agent
        {
            agent.answer(&question, answer);
            state.runs_from_now(&question.call);
        }
        state.answered.push(id.to_string());
        self.keep_note(&mut state);
    }

    /// Ends one of the tasks Claude has at work beside its turn
    /// (`Look::background`), by its id.
    pub fn stop_task(&self, id: &str) {
        let mut state = self.state();
        state.trouble.clear();
        if let Some(agent) = &mut state.agent {
            agent.stop_task(id);
        }
    }

    /// Has Claude stop what it does. What it asked needs no answer then.
    pub fn stop(&self) {
        let mut state = self.state();
        if !state.is_working {
            return;
        }
        state.is_stopping = true;
        state.doing = Doing::Stopping { since: Instant::now() };
        let questions: VecDeque<Question> = std::mem::take(&mut state.questions);
        if let Some(agent) = &mut state.agent {
            for question in &questions {
                agent.answer(question, &Answer::Deny);
            }
            agent.stop();
        }
        state.answered.extend(questions.into_iter().map(|question| question.id));
        self.keep_note(&mut state);
    }

    /// Turns Remote Control on or off. Does nothing while its program does not
    /// run.
    pub fn set_remote_control(&self, is_on: bool) {
        let mut state = self.state();
        state.trouble.clear();
        // On is kept once it is (`RemoteNews::Connected`).
        if !is_on {
            remote_control::note(self.folder(), false);
        }
        if !state.ask_agent(move |agent| agent.set_remote_control(is_on)) {
            return;
        }
        state.remote_control = if is_on { RemoteControl::Connecting } else { RemoteControl::Off };
        self.keep_note(&mut state);
    }

    /// A page shows it (`true`), or its tab is closed. A chat with no page
    /// goes on until Claude's turn is over, nothing it started is at work and
    /// Remote Control is off, and its program then ends.
    pub fn set_has_page(&self, has_page: bool) {
        let mut state = self.state();
        state.has_page = has_page;
        self.end_unseen(&mut state);
    }

    /// Whether the page that shows the chat plays an effect beside a command that
    /// runs for longer: not where the person asked their PC for less motion.
    pub fn set_has_effects(&self, has_effects: bool) {
        self.state().has_effects = has_effects;
    }

    fn end_unseen(&self, state: &mut State) {
        // What it started ends with it. The turn Claude begins when that is
        // done comes here again, and so does the one that answers what is
        // still queued. With Remote Control the person goes on elsewhere.
        if !state.has_page && !state.is_working && state.background.is_none() && state.queued.is_empty() && state.remote_control.is_off() {
            state.let_go();
        }
    }

    /// Takes in what the agent did, as the program number `program` said it,
    /// and wakes the window. What a window before this one heard already is
    /// taken in as where the agent is (`hear_again`).
    fn hear(&self, program: u32, event: AgentEvent, heard: Heard) {
        let mut state = self.state();
        if state.program != program || state.agent.is_none() {
            return;
        }
        if heard == Heard::Again {
            self.hear_again(&mut state, event);
            return;
        }
        // The words of a reply that has not ended yet show now, before what is
        // new.
        let unfinished: String = std::mem::take(&mut state.unfinished);
        if !unfinished.is_empty() {
            state.end_group();
            let State { markdown, last, .. } = &mut *state;
            begin(markdown, last, Author::Claude);
            state.arriving = Some(state.markdown.len());
            state.markdown.push_str(&unfinished);
        }
        match event {
            AgentEvent::TurnBegan => {
                state.is_working = true;
                if !state.is_stopping {
                    // Said from here, it thinks since the words.
                    state.thinks();
                }
            }
            // What was said here may be heard back too.
            AgentEvent::SaidElsewhere(words) => {
                if !state.remote_control.is_off() && words.trim() != state.said.words.trim() {
                    state.has_begun = true;
                    self.keep(&mut state, Author::You, words);
                }
            }
            AgentEvent::Thinks => state.thinks(),
            AgentEvent::Words(words) => {
                state.writes();
                if state.arriving.is_none() {
                    state.end_group();
                    let State { markdown, last, .. } = &mut *state;
                    begin(markdown, last, Author::Claude);
                    state.arriving = Some(state.markdown.len());
                }
                state.markdown.push_str(&words);
            }
            AgentEvent::Said(words) => match state.arriving.take() {
                // All of it arrived, but for what closes it.
                Some(start) => {
                    let whole: String = said_by_the_agent(&words);
                    let rest: Option<String> = whole.strip_prefix(&state.markdown[start..]).map(str::to_string);
                    state.markdown.push_str(&rest.unwrap_or_default());
                    self.write(&mut state, Author::Claude, words);
                }
                None => self.keep(&mut state, Author::Claude, words),
            },
            AgentEvent::Uses(id, call) => state.begins_tool(id, call),
            AgentEvent::Used(id, end) => {
                if let Some(at) = state.uses.iter().position(|tool| tool.id == id) {
                    let tool: ToolInUse = state.uses.remove(at);
                    let task: Option<KeptTask> = state.notes_start(&tool.call, &end);
                    let line: ToolLine = used(&tool.call, &end, &self.project, &self.session, &id, state.seconds_of(&tool));
                    self.add(&mut state, &Piece { task, ..Piece::of_tool(now(), line) });
                }
                state.uses_tools_or_thinks();
            }
            AgentEvent::Asks(question) => state.questions.push_back(question),
            // Answered elsewhere, with Remote Control.
            AgentEvent::AskGone(id) => {
                if let Some(question) = state.questions.iter().position(|question| question.id == id).and_then(|at| state.questions.remove(at)) {
                    state.runs_from_now(&question.call);
                }
            }
            AgentEvent::Named(name) => state.name = Some(name),
            AgentEvent::ConversationIs(id) => state.conversation = Some(id),
            AgentEvent::Picked(went) => {
                let before: Option<Picked> = state.picked_before.take();
                if let Err(why) = went {
                    // What answers goes on, now and at the next start.
                    let kept: Result<(), String> = before.map_or(Ok(()), |before| before.write(self.folder()));
                    state.trouble = cannot("change the model", kept.err().unwrap_or(why));
                }
                if let Some(agent) = &mut state.agent {
                    agent.tell_about_itself();
                }
            }
            AgentEvent::Compacts => state.doing = Doing::Compacting { since: Instant::now() },
            // How full its memory is now it says after this turn, or with its
            // next reply.
            AgentEvent::Compacted(tokens) => {
                self.keep(&mut state, Author::Storvald, format!("Compacted {} tokens: Claude goes on from a summary of the conversation.", short_number(tokens)));
                state.thinks();
            }
            AgentEvent::CompactFailed(why) => self.keep(&mut state, Author::Storvald, cannot("compact the conversation", why)),
            AgentEvent::AnswersAs(_) | AgentEvent::Context(_) | AgentEvent::ContextNow(_) | AgentEvent::Models(_) | AgentEvent::Background(_) | AgentEvent::TaskDid { .. } | AgentEvent::TaskEnded { .. } | AgentEvent::StopTaskFailed(_) => state.hear_about_itself(event, &self.models),
            AgentEvent::RemoteControl(_) | AgentEvent::RemoteControlFailed(_) => {
                let is_ended: bool = event == AgentEvent::RemoteControl(RemoteNews::Ended);
                state.hear_about_itself(event, &self.models);
                // One that can't connect now is tried again at the next start.
                if is_ended || matches!(state.remote_control, RemoteControl::On(_)) {
                    remote_control::note(self.folder(), !is_ended);
                }
                self.end_unseen(&mut state);
            }
            AgentEvent::TurnEnded(why) => {
                let was_stopped: bool = state.is_stopping;
                self.end_turn(&mut state, was_stopped || why.is_some());
                state.answered.clear();
                state.starts.clear();
                if let Some(agent) = &mut state.agent {
                    agent.turn_over();
                }
                if let Some(why) = why {
                    self.keep(&mut state, Author::Storvald, format!("Claude Code could not go on: {why}"));
                } else if was_stopped {
                    self.keep(&mut state, Author::Storvald, "Stopped.".to_string());
                }
                self.say_queued(&mut state);
                self.end_unseen(&mut state);
                // The turn filled its memory, and may have changed its model.
                if let Some(agent) = &mut state.agent {
                    agent.tell_about_itself();
                }
            }
            AgentEvent::Ended(why) => {
                state.let_go();
                let was_working: bool = state.is_working;
                self.end_turn(&mut state, true);
                if !why.is_empty() || was_working {
                    let why: &str = if why.is_empty() { "its program closed" } else { why.trim() };
                    self.keep(&mut state, Author::Storvald, format!("Claude Code ended: {why}"));
                }
            }
            // What was said to it waits for the new one.
            AgentEvent::Forgot => {
                state.let_go();
                state.context = None;
                self.end_turn(&mut state, true);
                state.has_begun = false;
                self.keep(&mut state, Author::Storvald, FORGOT.to_string());
                let said: Message = std::mem::take(&mut state.said);
                if !said.is_empty() {
                    state.queued.insert(0, said);
                }
            }
            // Shown above: the words of a reply that has not ended yet.
            AgentEvent::CaughtUp => {}
        }
        self.write_in_use(&mut state);
        self.keep_note(&mut state);
        drop(state);
        self.waker.wake();
    }

    /// Takes in what the agent did before a restart, which an earlier window
    /// kept already: where it is in its turn. Nothing is written, and no word
    /// shows before all of it was heard again (`AgentEvent::CaughtUp`).
    ///
    /// Whether it works comes from the earlier window's note: a turn the
    /// person began after these lines does not show in them.
    fn hear_again(&self, state: &mut State, event: AgentEvent) {
        match event {
            AgentEvent::Thinks | AgentEvent::TurnBegan => state.thinks(),
            AgentEvent::Words(words) => {
                state.writes();
                state.unfinished.push_str(&words);
            }
            AgentEvent::Said(_) => state.unfinished.clear(),
            AgentEvent::Uses(id, call) => state.begins_tool(id, call),
            AgentEvent::Used(id, end) => {
                if let Some(at) = state.uses.iter().position(|tool| tool.id == id) {
                    let tool: ToolInUse = state.uses.remove(at);
                    state.notes_start(&tool.call, &end);
                }
                state.uses_tools_or_thinks();
            }
            AgentEvent::Asks(question) if !state.answered.contains(&question.id) => state.questions.push_back(question),
            AgentEvent::AskGone(id) => state.questions.retain(|question| question.id != id),
            AgentEvent::Named(name) => state.name = Some(name),
            AgentEvent::ConversationIs(id) => state.conversation = Some(id),
            AgentEvent::AnswersAs(_) | AgentEvent::Context(_) | AgentEvent::ContextNow(_) | AgentEvent::Models(_) | AgentEvent::TaskEnded { .. } => state.hear_about_itself(event, &self.models),
            AgentEvent::Compacts => state.doing = Doing::Compacting { since: Instant::now() },
            AgentEvent::Compacted(_) => state.thinks(),
            // The note has them as they were last.
            AgentEvent::Background(_) | AgentEvent::TaskDid { .. } | AgentEvent::RemoteControl(_) | AgentEvent::RemoteControlFailed(_) | AgentEvent::SaidElsewhere(_) => {}
            AgentEvent::TurnEnded(_) => {
                state.unfinished.clear();
                state.uses.clear();
                state.questions.clear();
            }
            AgentEvent::Asks(_) | AgentEvent::Picked(_) | AgentEvent::StopTaskFailed(_) | AgentEvent::CompactFailed(_) | AgentEvent::Ended(_) | AgentEvent::Forgot | AgentEvent::CaughtUp => {}
        }
    }

    /// Nothing is at work any more. Words that never became whole stay as
    /// they arrived, and are kept. `is_cut_short`: a tool that still ran is kept
    /// as stopped.
    fn end_turn(&self, state: &mut State, is_cut_short: bool) {
        if let Some(start) = state.arriving.take() {
            let words: String = state.markdown[start..].to_string();
            let closed: String = said_by_the_agent(&words);
            let rest: Option<String> = closed.strip_prefix(words.trim_end()).map(str::to_string);
            state.markdown.push_str(&rest.unwrap_or_default());
            self.write(state, Author::Claude, words);
        }
        (state.is_working, state.is_stopping) = (false, false);
        // A next turn thinks since it began, not since this one did.
        state.doing = Doing::Nothing;
        for tool in std::mem::take(&mut state.uses) {
            if let Some(line) = stopped(&tool.call, &self.project, state.seconds_of(&tool)).filter(|_| is_cut_short) {
                self.add(state, &Piece::of_tool(now(), line));
            }
        }
        state.questions.clear();
    }

    /// Writes the line of the steps since the last words anew, for the page.
    fn write_in_use(&self, state: &mut State) {
        state.follow_effect();
        state.seconds_written = state.seconds_in_use();
        state.steps_serial += 1;
        let running: Vec<Step> = state.running(&self.project);
        state.in_use = (!running.is_empty() || !state.group.is_empty()).then(|| {
            let parted: &str = if state.markdown.is_empty() { "" } else { between(state.last, Author::Tool) };
            format!("{parted}{}", line_of(&state.group, &running, state.seconds_written, state.number_of_group(), state.effects.shown().map(|effect| effect.title))).into()
        });
    }

    /// Adds a finished piece to what shows and to the file.
    fn keep(&self, state: &mut State, by: Author, text: String) {
        self.add(state, &Piece::new(now(), by, text));
    }

    /// As `keep`, with the time `piece` has.
    fn add(&self, state: &mut State, piece: &Piece) {
        match self.append(state, piece) {
            Ok(bytes) => state.take_in(piece, bytes, self.folder()),
            // It shows all the same, and the chat says that it is not kept.
            Err(why) => {
                state.take_in(piece, 0..0, self.folder());
                state.say_not_kept(&self.file, &why);
            }
        }
    }

    /// Adds a finished piece that shows already to the file.
    fn write(&self, state: &mut State, by: Author, text: String) {
        if let Err(why) = self.append(state, &Piece::new(now(), by, text)) {
            state.say_not_kept(&self.file, &why);
        }
    }

    /// Adds `piece` to the end of the file.
    ///
    /// Returns where its line is there.
    fn append(&self, state: &mut State, piece: &Piece) -> std::io::Result<Range<u64>> {
        if piece.text.trim().is_empty() && piece.pictures.is_empty() {
            return Ok(0..0);
        }
        state.newest = Some(piece.clone());
        match piece.by {
            // What was said before is answered.
            Author::You => state.unheard.clear(),
            Author::Claude | Author::Storvald => state.unheard.push(piece.text.clone()),
            Author::Tool => {}
        }
        if let Some(whole) = &piece.whole {
            whole.write(self.folder())?;
        }
        let mut file: std::fs::File = std::fs::OpenOptions::new().create(true).read(true).append(true).open(&self.file)?;
        let mut line: String = serde_json::to_string(piece).map_err(std::io::Error::other)?;
        line.push('\n');
        // A line a crash tore stays a line of its own.
        if !ends_a_line(&mut file)? {
            line.insert(0, '\n');
        }
        let start: u64 = file.seek(SeekFrom::End(0))?;
        file.write_all(line.as_bytes())?;
        Ok(start..start + line.len() as u64)
    }
}

/// The bytes `bytes` of the file at `file`.
fn read_part(file: &Path, bytes: &Range<u64>) -> std::io::Result<Vec<u8>> {
    let mut file: std::fs::File = std::fs::File::open(file)?;
    file.seek(SeekFrom::Start(bytes.start))?;
    let mut part: Vec<u8> = Vec::new();
    file.take(bytes.end - bytes.start).read_to_end(&mut part)?;
    Ok(part)
}

/// Whether `file` is empty or its last byte ends a line.
fn ends_a_line(file: &mut std::fs::File) -> std::io::Result<bool> {
    if file.seek(SeekFrom::End(0))? == 0 {
        return Ok(true);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last: [u8; 1] = [0];
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

/// The moment now by the clock, in ms since 1970.
pub(crate) fn clock_ms() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

/// The date and the time now, as a piece has them.
fn now() -> String {
    jiff::ZonedDateTime::now().strftime("%Y-%m-%dT%H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_code::LiveSession;
    use crate::programs::{Console, ConsoleSize, FromProgram, HearConsole, HearProgram, KeptRun};
    use serde_json::json;
    use std::sync::mpsc::{self, Receiver, Sender};

    /// A keeper's programs, as a test says: the one chat's agent runs on, and
    /// says `lines` when heard again.
    struct Kept {
        /// The chat's (`Chat::keeper_key`).
        key: String,
        lines: Mutex<Vec<FromProgram>>,
        note: serde_json::Value,
        to_program: Mutex<Option<Receiver<String>>>,
    }

    impl Programs for Kept {
        fn kept(&self) -> Vec<KeptRun> {
            vec![KeptRun { key: self.key.clone(), has_console: false, has_ended: false }]
        }

        fn has(&self, _needed: crate::needed::Needed) -> bool {
            true
        }

        fn claude(&self) -> Option<PathBuf> {
            None
        }

        fn rinko(&self, _places: crate::live_program::RinkoPlaces<'_>) -> Option<PathBuf> {
            None
        }

        fn make_repository(&self, _folder: &Path) -> Result<(), String> {
            Ok(())
        }

        fn fetch_folder(&self, _repository: &str, _folder: &str, _into: &Path) -> Result<(), String> {
            Err("no network here".to_string())
        }

        fn sessions(&self) -> Result<Vec<LiveSession>, String> {
            Ok(Vec::new())
        }

        fn start_on_console(&self, _key: &str, _start: &ProgramStart, _size: ConsoleSize, _hear: HearConsole) -> Result<Box<dyn Console>, String> {
            Err("no console here".to_string())
        }

        fn programs_over(&self, _pid: u32) -> Vec<u32> {
            Vec::new()
        }

        fn has_started_any(&self, _pid: u32) -> bool {
            false
        }

        fn show_window(&self, _pid: u32, _folder: &Path) -> bool {
            false
        }

        fn start_piped(&self, _key: &str, _start: ProgramStart, _hear: HearProgram) -> Sender<String> {
            mpsc::channel().0
        }

        fn has_bin(&self, _place: &Path) -> bool {
            false
        }

        fn put_in_bin(&self, _place: &Path) -> Result<(), String> {
            Err(String::new())
        }

        fn delete_for_good(&self, _place: &Path) -> Result<(), String> {
            Err(String::new())
        }

        fn show_in_folder(&self, _place: &Path) -> Result<(), String> {
            Err(String::new())
        }

        /// Its lines come on a thread, after the answer, as a keeper's do.
        fn attach_piped(&self, _key: &str, mut hear: HearProgram) -> Option<(Sender<String>, serde_json::Value)> {
            let lines: Vec<FromProgram> = std::mem::take(&mut *self.lines.lock().unwrap());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(50));
                lines.into_iter().for_each(&mut hear);
            });
            let (to_program, said): (Sender<String>, Receiver<String>) = mpsc::channel();
            *self.to_program.lock().unwrap() = Some(said);
            Some((to_program, self.note.clone()))
        }
    }

    fn line(value: serde_json::Value) -> String {
        value.to_string()
    }

    /// A Storvald from before pictures wrote a message as a text: its note is
    /// read by the one it is updated to, and the other way round.
    #[test]
    fn a_note_goes_from_one_version_to_the_next() {
        let note = json!({ "is_working": true, "is_stopping": false, "waiting": ["then the boss"], "said": "Make it fire", "is_nameless": false, "name": null, "answered": [] });
        let read: ChatNote = serde_json::from_value(note.clone()).expect("the note of the version before");
        assert_eq!((read.queued.as_slice(), &read.said), (["then the boss".into()].as_slice(), &"Make it fire".into()));
        assert_eq!(serde_json::to_value(&read).expect("written"), note);
        let with_picture = ChatNote { queued: vec![Message { words: String::new(), pictures: vec!["pictures/a.png".to_string()] }], ..read };
        let kept: serde_json::Value = serde_json::to_value(&with_picture).expect("written");
        assert_eq!(serde_json::from_value::<ChatNote>(kept).expect("read"), with_picture);
    }

    /// A chat in the middle of Claude's turn as Storvald restarts: what the
    /// window before kept stays as it was, once; what Claude does shows again;
    /// a question the person answered does not come back; the words of a reply
    /// that had not ended go on where they were.
    ///
    /// Red when a piece is written twice, an answered question asks again, or
    /// the reply's first words are lost.
    #[test]
    fn a_turn_goes_on_through_a_restart() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_chat_restart_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file: PathBuf = folder.join(FILE_NAME);
        let kept = |by: Author, text: &str| serde_json::to_string(&Piece::new("2026-12-20T10:00:00".to_string(), by, text.to_string())).unwrap();
        std::fs::write(&file, [kept(Author::You, "Why is the boss slow?"), kept(Author::Claude, "Looking."), kept(Author::Tool, "Read `boss.rs`")].join("\n") + "\n").unwrap();
        let ask = |id: &str| line(json!({ "type": "control_request", "request_id": id, "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "ls" } } }));
        let again: Vec<FromProgram> = [
            line(json!({ "type": "system", "subtype": "init" })),
            line(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Looking." }] } })),
            line(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t1", "name": "Read", "input": { "file_path": "boss.rs" } }] } })),
            line(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "fn boss() {}" }] } })),
            ask("answered"),
            ask("asks"),
            line(json!({ "type": "stream_event", "event": { "delta": { "text": "Found it" } } })),
        ].into_iter().map(FromProgram::Again).collect();
        let new: Vec<FromProgram> = vec![FromProgram::CaughtUp, FromProgram::Line(line(json!({ "type": "stream_event", "event": { "delta": { "text": ": the speed" } } }))), FromProgram::Line(line(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Found it: the speed." }] } })))];
        let note: serde_json::Value = serde_json::to_value(ChatNote { is_working: true, answered: vec!["answered".to_string()], ..ChatNote::default() }).unwrap();
        let chat: Arc<Chat> = Chat::new(&folder, "s", file.clone(), None, Arc::new(KnownModels::new(None)), Waker::for_test(|| {}));
        let programs: Arc<dyn Programs> = Arc::new(Kept { key: chat.keeper_key(), lines: Mutex::new(again.into_iter().chain(new).collect()), note, to_program: Mutex::new(None) });
        assert!(chat.reattach(&programs), "its agent runs on in the keeper");
        let began: std::time::Instant = std::time::Instant::now();
        while !chat.state().newest.as_ref().is_some_and(|piece| piece.text == "Found it: the speed.") {
            assert!(began.elapsed() < std::time::Duration::from_secs(10), "the reply ends");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let written: Vec<String> = pieces_in(&std::fs::read_to_string(&file).unwrap()).into_iter().map(|piece| piece.text).collect();
        assert_eq!(written, ["Why is the boss slow?", "Looking.", "Read `boss.rs`", "Found it: the speed."], "each piece once");
        let look: Look = chat.look(0);
        assert_eq!(look.markdown_count("Found it"), 1, "{}", look.more);
        assert!(look.is_working, "the note says Claude works");
        assert_eq!(look.question.map(|question| question.id).as_deref(), Some("asks"));
        assert_eq!(look.more_questions, 0, "the answered one does not ask again");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// An effect plays beside a command that ran for two seconds, with its title
    /// before the command's words, until the command ends.
    ///
    /// Red when the words of each quick command jump, when one plays beside a
    /// file that is read, or where the PC is asked for less motion.
    #[test]
    fn an_effect_plays_beside_a_command_that_ran_for_a_while() {
        let folder: PathBuf = std::env::temp_dir().join("storvald_chat_effect");
        for (tool, ran_ms, has_effects, plays) in [("Bash", 2_100, true, true), ("PowerShell", 90_000, true, true), ("Bash", 900, true, false), ("Bash", 2_100, false, false), ("Read", 90_000, true, false)] {
            let chat: Arc<Chat> = Chat::new(&folder, "s", folder.join(FILE_NAME), None, Arc::new(KnownModels::new(None)), Waker::for_test(|| {}));
            chat.set_has_effects(has_effects);
            chat.state().began_before.insert("a".to_string(), clock_ms() - ran_ms);
            chat.state().begins_tool("a".to_string(), ToolCall { name: tool.to_string(), input: json!({ "command": "cargo test", "file_path": "boss.rs" }) });
            chat.write_in_use(&mut chat.state());
            let look: Look = chat.look(0);
            let line: String = look.in_use.expect("the tool's line").to_string();
            let says: String = format!("{tool} for {ran_ms} ms: {line}");
            assert_eq!((look.effect.is_some(), line.contains("- [tool_effect] <span style='color:#D97757'>"), line.contains("- [tool_running] [")), (plays, plays, !plays), "{says}");
            assert!(look.effect.is_none_or(|effect| line.contains(&plain(effect.title))), "{says}");
            chat.state().uses.clear();
            assert!(chat.look(0).effect.is_none(), "{says}: it ended");
        }
    }

    /// A command that runs while Storvald restarts says how long it has run since
    /// it began, and the window after the next restart knows it too. One that a
    /// note does not tell of has run since this window heard of it.
    ///
    /// Red when a build of ten minutes says "3s" after an update.
    #[test]
    fn a_command_runs_on_through_a_restart() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_chat_ran_on_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let uses = |id: &str| line(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": id } }] } }));
        let began_ms: u64 = clock_ms() - 83_000;
        let note: serde_json::Value = serde_json::to_value(ChatNote { is_working: true, began: BTreeMap::from([("build".to_string(), began_ms), ("ended".to_string(), 7)]), ..ChatNote::default() }).unwrap();
        let chat: Arc<Chat> = Chat::new(&folder, "s", folder.join(FILE_NAME), None, Arc::new(KnownModels::new(None)), Waker::for_test(|| {}));
        let lines: Vec<FromProgram> = vec![FromProgram::Again(uses("build")), FromProgram::CaughtUp, FromProgram::Line(uses("test"))];
        let programs: Arc<dyn Programs> = Arc::new(Kept { key: chat.keeper_key(), lines: Mutex::new(lines), note, to_program: Mutex::new(None) });
        assert!(chat.reattach(&programs));
        let began: Instant = Instant::now();
        let in_use = || chat.look(0).in_use.unwrap_or_default();
        while !in_use().contains("Running 2 commands 1m ") {
            assert!(began.elapsed() < Duration::from_secs(10), "it uses both: {}", in_use());
            std::thread::sleep(Duration::from_millis(10));
        }
        let times: Vec<String> = chat.steps(0, 0).running.iter().map(Step::end_and_time).collect();
        assert!(times[0].starts_with("1m ") && !times[1].contains('m'), "{times:?}");
        let noted: ChatNote = serde_json::from_value(chat.state().noted.clone().expect("a note")).expect("read");
        assert_eq!((noted.began.len(), noted.began["build"]), (2, began_ms), "those that run: {:?}", noted.began);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// What the person says in the first moment after a restart goes to the
    /// program that ran on, after what waited there.
    ///
    /// Red when another program starts beside it: the keeper then ends both.
    #[test]
    fn words_right_after_a_restart_go_to_the_same_program() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_chat_first_words_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let chat: Arc<Chat> = Chat::new(&folder, "s", folder.join(FILE_NAME), None, Arc::new(KnownModels::new(None)), Waker::for_test(|| {}));
        let remote_control: RemoteControl = RemoteControl::On("https://claude.ai/code/s1".to_string());
        let note: serde_json::Value = serde_json::to_value(ChatNote { queued: vec!["Before".into()], remote_control, ..ChatNote::default() }).unwrap();
        let kept: Arc<Kept> = Arc::new(Kept { key: chat.keeper_key(), lines: Mutex::new(vec![FromProgram::CaughtUp]), note, to_program: Mutex::new(None) });
        let programs: Arc<dyn Programs> = kept.clone();
        chat.say("After");
        chat.start(&programs, |_| Err("another program is looked for".to_string()));
        let has_heard = || kept.to_program.lock().unwrap().as_ref().is_some_and(|lines| lines.try_iter().any(|line| line.contains("Before\\n\\nAfter")));
        let began: std::time::Instant = std::time::Instant::now();
        while !has_heard() {
            assert!(began.elapsed() < std::time::Duration::from_secs(10), "it hears them: {:?}", chat.look(0));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(chat.is_running() && chat.look(0).queued.is_empty());
        assert!(chat.has_remote_control() && remote_control::is_left_on(&folder), "after the next close of Storvald too");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A message no program has is in its file, so an end by force does not
    /// lose it. One that waits for Claude's turn to end is in the note alone
    /// while a keeper runs the program on, and in the file when the program
    /// ends with the window.
    ///
    /// Red when the window after an update has a message twice: in the box and
    /// among those that wait for Claude.
    #[test]
    fn a_message_waits_in_one_place() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_chat_one_place_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let new_chat = || Chat::new(&folder, "s", folder.join(FILE_NAME), None, Arc::new(KnownModels::new(None)), Waker::for_test(|| {}));
        let in_file = || std::fs::read_to_string(folder.join(QUEUED_FILE_NAME)).ok().map(|text| serde_json::from_str::<Vec<Message>>(&text).expect("a list of messages"));
        let chat: Arc<Chat> = new_chat();
        chat.say("First");
        assert_eq!(in_file(), Some(vec!["First".into()]), "no program has it");
        let programs: Arc<dyn Programs> = Arc::new(Kept { key: chat.keeper_key(), lines: Mutex::default(), note: json!(null), to_program: Mutex::new(None) });
        assert!(chat.reattach(&programs));
        assert_eq!(in_file(), None, "Claude has it");
        chat.say("Second");
        assert_eq!((chat.look(0).queued, in_file()), (vec!["Second".into()], None), "the note has it");
        chat.quit(false);
        assert!(chat.is_running() && in_file().is_none(), "the note goes on with the program");
        chat.quit(true);
        assert_eq!(in_file(), Some(vec!["Second".into()]), "the note ends with the program");

        let next: Arc<Chat> = new_chat();
        next.load();
        assert_eq!((next.given_back(), next.look(0).queued.len()), ("Second".into(), 0), "for the box, not said by itself");
        next.say("Third");
        assert_eq!(in_file(), Some(vec!["Second".into(), "Third".into()]));
        next.forget_given_back(&"Second".into());
        assert_eq!(in_file(), Some(vec!["Third".into()]), "the page has the other");
        let _ = std::fs::remove_dir_all(&folder);
    }

    impl Look {
        fn markdown_count(&self, words: &str) -> usize {
            self.more.matches(words).count()
        }
    }
}
