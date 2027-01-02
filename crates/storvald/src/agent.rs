//! An AI agent at work in one chat, behind one trait (`Agent`): Storvald says
//! something to it, answers what it asks, and hears what it does as
//! `AgentEvent`s. Claude Code (`ClaudeAgent`) is the one there is.
//!
//! Needed so the chat knows nothing of Claude Code's own lines: another
//! agent, or another way to talk to this one, takes its place here
//! (docs/todo-claude.md/CL2).
//!
//! Claude Code runs with `-p --input-format stream-json --output-format
//! stream-json`: one program for a whole chat, a line of JSON each way for
//! each thing said. What a line holds was read from real runs of version
//! 2.1.352 (`tests/streams/`); the question and the answer of a permission
//! are in no document of it. How a question with choices is answered is in
//! the docs of its SDK ("Handle approvals and user input").

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::claude_code::ProgramStart;
use crate::programs::{FromProgram, HearProgram, Programs};
use crate::steps::counted;

/// What a chat asks of its agent. Each call returns at once: what comes of
/// it is heard as events.
pub trait Agent: Send {
    /// Says `words` to it, the person's, with `pictures` beside them: the bytes
    /// of PNG files. One of the two may be empty.
    fn say(&mut self, words: &str, pictures: &[Vec<u8>]);

    /// Has it name the chat after `words`, the first the person said in it.
    /// The name is heard as `AgentEvent::Named`, or never.
    fn name_after(&mut self, words: &str);

    /// Answers `question`.
    fn answer(&mut self, question: &Question, answer: &Answer);

    /// Has it stop what it does. It hears the next words as before.
    fn stop(&mut self);

    /// Ends the task with this id, one it has at work beside its turn
    /// (`AgentEvent::Background` is heard without it then). It is told that the
    /// person did, and says so in a turn of its own when the task was a helper.
    /// One that ended already is no mistake. When it could not:
    /// `AgentEvent::StopTaskFailed`.
    fn stop_task(&mut self, id: &str);

    /// Keeps `note` for a window after a restart (`Programs::keep_note`): what
    /// the chat knows that the agent's own words do not say.
    fn keep_note(&mut self, note: Value);

    /// Its turn is over: what it said in it is not needed again after a
    /// restart (`Programs::turn_over`).
    fn turn_over(&mut self);

    /// Has it say which model answers and how full its memory of the chat is.
    /// Heard as `AgentEvent::AnswersAs` and `AgentEvent::Context`, or never.
    fn tell_about_itself(&mut self);

    /// Has it say which models it offers. Heard as `AgentEvent::Models`.
    fn list_models(&mut self);

    /// Has another model answer from the next words on, or this one think
    /// harder or less hard. How that went is heard as `AgentEvent::Picked`.
    fn pick(&mut self, pick: &Pick);

    /// Turns Remote Control on or off: with it on, the person goes on with the
    /// chat from claude.ai or their phone. How that went is heard as
    /// `AgentEvent::RemoteControl` or `AgentEvent::RemoteControlFailed`.
    fn set_remote_control(&mut self, is_on: bool);
}

/// The model that answers in a chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answerer {
    /// The agent's own name for it (`claude-opus-5-6`).
    pub model: String,
    /// How hard it thinks before it answers, in the agent's own word
    /// (`xhigh`). `None` for a model that has no such choice.
    pub effort: Option<String>,
}

/// A model an agent offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    /// What it is asked for by (`opus`).
    pub id: String,
    /// The agent's own name for the model that is now (`claude-opus-5-6`), as
    /// `Answerer::model` has it.
    pub model: String,
    /// How hard it can think, in the agent's own words, the least first.
    pub efforts: Vec<String>,
    /// An older one, which the agent itself lists apart.
    pub is_older: bool,
}

/// What the person picks for the answers to come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The model with this id (`Model::id`).
    Model(String),
    /// How hard it thinks: one of the model's `efforts`.
    Effort(String),
}

/// How much of a chat's memory is in use. The agent sums a chat up when it is
/// nearly full, and forgets the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextUse {
    /// The pieces of words (tokens) the agent reads again with each message.
    pub tokens: u64,
    /// How many of them it can hold. `None`: no agent said it of this model
    /// yet.
    pub room: Option<u64>,
}

impl ContextUse {
    /// In whole percent, as Claude Code itself rounds it.
    pub fn percent(self) -> Option<u64> {
        self.room.map(|room| (self.tokens as f64 * 100.0 / room.max(1) as f64).round() as u64)
    }
}

/// What an agent has at work beside its turn: it hears of their end by itself,
/// and begins a turn of its own then.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "KeptBackground", into = "KeptBackground")]
pub struct Background {
    pub tasks: Vec<Task>,
}

impl Background {
    pub fn is_none(&self) -> bool {
        self.tasks.is_empty()
    }

    /// Helpers it started, each an agent of its own.
    pub fn agents(&self) -> usize {
        self.tasks.iter().filter(|task| !task.is_command).count()
    }

    /// Commands: a build, a server. A person reads "tasks": "Commands" are what
    /// the agent waits for in its turn.
    pub fn commands(&self) -> usize {
        self.tasks.len() - self.agents()
    }

    /// All of them in few words: `3 background tasks`, and with helpers among
    /// them `2 agents, 1 background task`. `None` when none runs.
    pub fn in_words(&self) -> Option<String> {
        let parts = [(self.agents(), "agent"), (self.commands(), "background task")];
        let words: Vec<String> = parts.into_iter().filter(|(count, _)| *count > 0).map(|(count, thing)| counted(count, thing)).collect();
        (!words.is_empty()).then(|| words.join(", "))
    }
}

/// One of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    /// The agent's own number for it.
    pub id: String,
    /// It is a command, not a helper.
    pub is_command: bool,
    /// What it does, in the agent's words ("Review the colors").
    pub what: String,
    /// The kind of helper it is (`general-purpose`). Empty for a command.
    pub kind: String,
    /// When a chat heard of it first (`14:05`), and that moment in milliseconds
    /// since 1970. 0: an older Storvald kept none.
    pub since: String,
    pub began_ms: u64,
    /// How often it used a tool, and which one last. Nothing for a command.
    pub uses: u64,
    pub last_tool: String,
    /// What it was started with. `None` when no chat heard it: a Storvald from
    /// before this kept nothing of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<TaskStart>,
}

/// How a task ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskEnd {
    Worked,
    Failed,
    /// Somebody stopped it, or its agent ended first.
    Stopped,
}

impl TaskEnd {
    /// The tasks that `words`, which Claude Code says to its agent, tell the end
    /// of, by their ids.
    ///
    /// Gotcha: the agent hears more ends than a chat does. Those that come within
    /// its turn stand in no line of its own.
    fn all_in(words: &str) -> Vec<(String, TaskEnd)> {
        let of = |note: &str| {
            let part = |name: &str| Some(note.split_once(&format!("<{name}>"))?.1.split_once(&format!("</{name}>"))?.0.trim().to_string());
            let end: TaskEnd = match part("status")?.as_str() {
                "completed" => TaskEnd::Worked,
                "failed" => TaskEnd::Failed,
                "killed" | "stopped" => TaskEnd::Stopped,
                _ => return None,
            };
            Some((part("task-id")?, end))
        };
        words.split("<task-notification>").skip(1).filter_map(of).collect()
    }
}

/// What a task was started with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskStart {
    /// The tool that started it: `Bash`.
    pub tool: String,
    /// The command, or what a helper was asked to do.
    pub asked: String,
    /// The file on this PC that a command writes to as it runs. `None` for a
    /// helper: what it finds comes with its answer.
    pub output: Option<PathBuf>,
}

/// The task that a tool's use started, as the use's line in a chat's file keeps
/// it. The line has the command already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptTask {
    pub id: String,
    /// As `TaskStart::output`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<PathBuf>,
}

impl TaskStart {
    /// What `call`, answered with `end`, started beside the turn, and the task's
    /// id.
    ///
    /// Needed because Claude Code's list of tasks says no command
    /// (`background_tasks_changed`): the answer to the tool's use has the id and
    /// the file.
    ///
    /// Returns `None` for a tool that was done with its answer.
    pub fn of(call: &ToolCall, end: &ToolEnd) -> Option<(String, TaskStart)> {
        let text = |value: &Value| value.as_str().filter(|text| !text.is_empty()).map(str::to_string);
        let id: String = text(&end.result["backgroundTaskId"]).or_else(|| text(&end.result["agentId"]).filter(|_| end.result["status"] == "async_launched"))?;
        let asked: String = text(&call.input["command"]).or_else(|| text(&call.input["prompt"])).unwrap_or_default();
        Some((id, TaskStart { tool: call.name.clone(), asked: asked.trim().to_string(), output: text(&end.result["backgroundOutputPath"]).map(PathBuf::from) }))
    }
}

/// `Background` in a chat's note, which goes from one version of Storvald to
/// the next over an update: one from before the tasks' names reads and writes
/// the counts alone.
#[derive(Serialize, Deserialize)]
struct KeptBackground {
    agents: usize,
    commands: usize,
    #[serde(default)]
    tasks: Vec<Task>,
}

impl From<KeptBackground> for Background {
    fn from(kept: KeptBackground) -> Background {
        let nameless = |is_command: bool, count: usize| std::iter::repeat_n(Task { is_command, ..Task::default() }, count);
        Background { tasks: if kept.tasks.is_empty() { nameless(false, kept.agents).chain(nameless(true, kept.commands)).collect() } else { kept.tasks } }
    }
}

impl From<Background> for KeptBackground {
    fn from(background: Background) -> KeptBackground {
        KeptBackground { agents: background.agents(), commands: background.commands(), tasks: background.tasks }
    }
}

/// Whether the person can go on with a chat from claude.ai or their phone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemoteControl {
    #[default]
    Off,
    /// Turned on, and not connected yet.
    Connecting,
    /// On: the address of the chat's web page.
    On(String),
    /// The connection is lost, and the agent looks for it again.
    Reconnecting(String),
}

impl RemoteControl {
    pub fn is_off(&self) -> bool {
        *self == RemoteControl::Off
    }

    /// Takes in what an agent says of it: `news`. A connection that comes up
    /// again has the address it had.
    pub fn hear(&mut self, news: RemoteNews) {
        *self = match (std::mem::take(self), news) {
            // Turned off meanwhile.
            (RemoteControl::Off, _) | (_, RemoteNews::Ended) => RemoteControl::Off,
            (_, RemoteNews::Connected(page)) => RemoteControl::On(page),
            (RemoteControl::On(page), RemoteNews::Lost) => RemoteControl::Reconnecting(page),
            (RemoteControl::Reconnecting(page), RemoteNews::Back) => RemoteControl::On(page),
            (as_it_was, RemoteNews::Lost | RemoteNews::Back) => as_it_was,
        };
    }
}

/// What an agent says of Remote Control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteNews {
    /// It is on, with this address.
    Connected(String),
    /// Its connection is lost, and comes back by itself.
    Lost,
    Back,
    /// It is over: another program took the chat, or a rule of the person's
    /// organization forbids it.
    Ended,
}

/// What the person answers to a `Question`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// It may do what it asked.
    Allow,
    /// It may not.
    Deny,
    /// For each question with choices it asks (`ToolCall::asked`), in their
    /// order, the words that were picked or written. `None`: passed over.
    Words(Vec<Option<String>>),
}

/// A question with choices.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub question: String,
    pub choices: Vec<Choice>,
    /// More than one of them can be picked.
    pub takes_many: bool,
}

/// One choice of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    /// The words that answer the question when it is picked.
    pub label: String,
    /// What it means. May be empty.
    pub about: String,
}

/// Claude Code's tool that asks the person questions with choices.
const ASK_TOOL: &str = "AskUserQuestion";

/// What Claude Code is told of a question that was passed over: the words its
/// docs give.
const PASSED_OVER: &str = "The user skipped this question";

/// Something the agent may do only when the person says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    /// The agent's own number for it.
    pub id: String,
    pub call: ToolCall,
    /// What the agent says of it in a few words (`notes.txt`). May be empty.
    pub about: String,
}

/// A tool the agent uses: reads a file, changes one, runs a command.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolCall {
    /// The tool's name (`Edit`, `Bash`).
    pub name: String,
    /// What it is used with, as the tool takes it.
    pub input: Value,
}

impl ToolCall {
    /// The questions with choices it asks. Empty for every tool but the one
    /// that asks.
    pub fn asked(&self) -> Vec<Asked> {
        if self.name != ASK_TOOL {
            return Vec::new();
        }
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let choice = |choice: &Value| Choice { label: text(&choice["label"]), about: text(&choice["description"]) };
        let asked = |asked: &Value| Asked { question: text(&asked["question"]), choices: asked["options"].as_array().into_iter().flatten().map(choice).collect(), takes_many: asked["multiSelect"] == true };
        self.input["questions"].as_array().into_iter().flatten().map(asked).collect()
    }

    /// What it is answered with: its own questions, with `words` for each.
    fn answered(&self, words: &[Option<String>]) -> Value {
        let mut input: Value = self.input.clone();
        let mut answers: serde_json::Map<String, Value> = serde_json::Map::new();
        let mut passed_over: serde_json::Map<String, Value> = serde_json::Map::new();
        for (asked, words) in self.asked().into_iter().zip(words) {
            if words.is_none() {
                passed_over.insert(asked.question.clone(), json!({ "unanswered": "skipped" }));
            }
            answers.insert(asked.question, words.as_deref().unwrap_or(PASSED_OVER).into());
        }
        input["answers"] = answers.into();
        if !passed_over.is_empty() {
            input["annotations"] = passed_over.into();
        }
        input
    }
}

/// How a tool's use ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolEnd {
    /// What the agent reads of it.
    pub text: String,
    /// It did not work, or was refused.
    pub is_error: bool,
    /// What it did, in fields: the lines an edit changed.
    pub result: Value,
}

/// What an agent does, as a chat hears it.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentEvent {
    /// A turn begins: the person said something, or a helper reported back.
    TurnBegan,
    /// It thinks: no words yet.
    Thinks,
    /// More words of its reply.
    Words(String),
    /// A part of its reply is whole: all its words, those heard before too.
    Said(String),
    /// It uses a tool, under a number of its own.
    Uses(String, ToolCall),
    /// The use with that number ended.
    Used(String, ToolEnd),
    Asks(Question),
    /// The question with that number needs no answer any more.
    AskGone(String),
    /// It gave the chat a name.
    Named(String),
    /// Claude Code's id of the conversation it holds: said as each turn
    /// begins, and another one once the person began it anew (`/clear`).
    ConversationIs(String),
    /// Which model answers.
    AnswersAs(Answerer),
    /// How full its memory of the chat is.
    Context(ContextUse),
    /// Its memory of the chat holds this many tokens now, in the room it had.
    ContextNow(u64),
    /// The models it offers. None: this version of it has no such list.
    Models(Vec<Model>),
    /// It took what the person picked (`Agent::pick`), or why it did not.
    Picked(Result<(), String>),
    /// It sums the chat up, and forgets the rest: the person asked for it, or
    /// its memory is nearly full.
    Compacts,
    /// It did. Its memory of the chat held this many tokens before.
    Compacted(u64),
    /// It could not, and why.
    CompactFailed(String),
    /// What it has at work beside its turn now. `Task::since` is empty, and so
    /// is what a task did: `TaskDid` says that.
    Background(Background),
    /// The task with this id ended, and how.
    TaskEnded { id: String, end: TaskEnd },
    /// The task with this id used a tool, this one: so many uses by now.
    TaskDid { id: String, uses: u64, last_tool: String },
    /// A task could not be ended (`Agent::stop_task`), and why.
    StopTaskFailed(String),
    RemoteControl(RemoteNews),
    /// Remote Control could not be turned on, and why.
    RemoteControlFailed(String),
    /// The person said this in it elsewhere: on claude.ai, on their phone.
    SaidElsewhere(String),
    /// Its turn is over: it waits for the person. `None`: it did what it
    /// wanted, or was stopped; else why it could not go on.
    TurnEnded(Option<String>),
    /// Its program has ended. Not empty: why, in the program's own words.
    Ended(String),
    /// Its program has ended: it was to go on with a conversation it does
    /// not have any more.
    Forgot,
    /// All it did before a restart was heard again (`Heard::Again`): what
    /// comes now is new.
    CaughtUp,
}

/// Whether an event is news.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    New,
    /// A window before this one heard it already, before a restart: it says
    /// where the agent is, and nothing of it is kept a second time.
    Again,
}

/// What hears an agent's events, on a thread of its own.
pub type Hear = Box<dyn FnMut(AgentEvent, Heard) + Send>;

/// The numbers of what Storvald itself asks of Claude Code: to stop, to end a
/// task beside its turn, a name for the chat, its settings, how full its memory is, which models it has, to
/// answer with another one, and to turn Remote Control on or off.
const STOP_ID: &str = "storvald-stop";
const STOP_TASK_ID: &str = "storvald-stop-task";
const NAME_ID: &str = "storvald-name";
const SETTINGS_ID: &str = "storvald-settings";
const CONTEXT_ID: &str = "storvald-context";
const MODELS_ID: &str = "storvald-models";
const PICK_ID: &str = "storvald-pick";
const REMOTE_ON_ID: &str = "storvald-remote-on";
const REMOTE_OFF_ID: &str = "storvald-remote-off";

/// Claude Code, as a program that takes and gives lines.
pub struct ClaudeAgent {
    to_claude: Sender<String>,
    programs: Arc<dyn Programs>,
    /// What its program is known by (`Programs::start_piped`).
    key: String,
}

/// What hears the lines of Claude Code's program, for `hear`.
fn hearing(mut hear: Hear) -> HearProgram {
    Box::new(move |said| match said {
        FromProgram::Line(line) => read_line(&line, &mut |event| hear(event, Heard::New)),
        FromProgram::Again(line) => read_line(&line, &mut |event| hear(event, Heard::Again)),
        FromProgram::CaughtUp => hear(AgentEvent::CaughtUp, Heard::New),
        FromProgram::Ended(why) if why.contains(NO_CONVERSATION) => hear(AgentEvent::Forgot, Heard::New),
        FromProgram::Ended(why) => hear(AgentEvent::Ended(why), Heard::New),
    })
}

impl ClaudeAgent {
    /// Starts `start` (`claude_code::session_in_chat`), known as `key`, and
    /// calls `hear` with what it does. Returns at once: the program starts on
    /// a thread, and what is said meanwhile waits for it.
    ///
    /// The program ends when this is dropped.
    pub fn start(programs: &Arc<dyn Programs>, key: &str, start: ProgramStart, hear: Hear) -> ClaudeAgent {
        let to_claude: Sender<String> = programs.start_piped(key, start, hearing(hear));
        ClaudeAgent { to_claude, programs: programs.clone(), key: key.to_string() }
    }

    /// Hears again the program an earlier window started as `key`, when it
    /// runs on in a keeper (`Programs::attach_piped`): `hear` gets what it
    /// did in its turn as `Heard::Again`, then what is new.
    ///
    /// Returns it, with the note the earlier window kept; `None` when no such
    /// program runs.
    pub fn attach(programs: &Arc<dyn Programs>, key: &str, hear: Hear) -> Option<(ClaudeAgent, Value)> {
        let (to_claude, note): (Sender<String>, Value) = programs.attach_piped(key, hearing(hear))?;
        Some((ClaudeAgent { to_claude, programs: programs.clone(), key: key.to_string() }, note))
    }

    /// Hands `line` over. A program that has ended takes none: the chat
    /// hears of the end by itself.
    fn send(&self, line: &Value) {
        let _ = self.to_claude.send(line.to_string());
    }
}

impl Agent for ClaudeAgent {
    fn say(&mut self, words: &str, pictures: &[Vec<u8>]) {
        let picture = |bytes: &Vec<u8>| json!({ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(bytes) } });
        // Before the words, where Claude reads them best.
        let mut content: Vec<Value> = pictures.iter().map(picture).collect();
        if !words.is_empty() {
            content.push(json!({ "type": "text", "text": words }));
        }
        self.send(&json!({ "type": "user", "message": { "role": "user", "content": content } }));
    }

    /// Claude Code names a session in a terminal by itself, and one that
    /// talks in lines only when it is asked, as its editor extension does.
    /// `persist` has it keep the name: its own list of sessions shows it.
    fn name_after(&mut self, words: &str) {
        self.send(&json!({ "type": "control_request", "request_id": NAME_ID, "request": { "subtype": "generate_session_title", "description": words, "persist": true } }));
    }

    fn answer(&mut self, question: &Question, answer: &Answer) {
        let answer: Value = match answer {
            Answer::Allow => json!({ "behavior": "allow", "updatedInput": question.call.input }),
            Answer::Deny => json!({ "behavior": "deny", "message": DENIED }),
            Answer::Words(words) => json!({ "behavior": "allow", "updatedInput": question.call.answered(words) }),
        };
        self.send(&json!({ "type": "control_response", "response": { "subtype": "success", "request_id": question.id, "response": answer } }));
    }

    fn stop(&mut self) {
        self.send(&json!({ "type": "control_request", "request_id": STOP_ID, "request": { "subtype": "interrupt" } }));
    }

    /// Claude Code 2.1.354 ends either kind in 30 ms, and answers the same for
    /// an id it does not know.
    fn stop_task(&mut self, id: &str) {
        self.send(&json!({ "type": "control_request", "request_id": STOP_TASK_ID, "request": { "subtype": "stop_task", "task_id": id } }));
    }

    fn keep_note(&mut self, note: Value) {
        self.programs.keep_note(&self.key, note);
    }

    fn turn_over(&mut self) {
        self.programs.turn_over(&self.key);
    }

    /// Two requests, answered in a second with no word said to the model, at
    /// no cost. A version that does not know them says so, which is heard as
    /// nothing.
    fn tell_about_itself(&mut self) {
        for (id, asked) in [(SETTINGS_ID, "get_settings"), (CONTEXT_ID, "get_context_usage")] {
            self.send(&json!({ "type": "control_request", "request_id": id, "request": { "subtype": asked } }));
        }
    }

    fn list_models(&mut self) {
        self.send(&json!({ "type": "control_request", "request_id": MODELS_ID, "request": { "subtype": "list_models" } }));
    }

    fn pick(&mut self, pick: &Pick) {
        let request: Value = match pick {
            Pick::Model(id) => json!({ "subtype": "set_model", "model": id }),
            Pick::Effort(effort) => json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": effort } }),
        };
        self.send(&json!({ "type": "control_request", "request_id": PICK_ID, "request": request }));
    }

    fn set_remote_control(&mut self, is_on: bool) {
        self.send(&json!({ "type": "control_request", "request_id": if is_on { REMOTE_ON_ID } else { REMOTE_OFF_ID }, "request": { "subtype": "remote_control", "enabled": is_on } }));
    }
}

/// What Claude Code says when it has no conversation to go on with: it
/// deletes one nobody used for a month, unless the person set it otherwise.
const NO_CONVERSATION: &str = "No conversation found";

/// How the summary starts that a chat goes on from once it was compacted.
const SUMMARY: &str = "This session is being continued from a previous conversation";

/// What the agent is told when the person pressed Deny.
pub const DENIED: &str = "The person pressed Deny.";

/// The text in `value`: itself, or the texts of its parts, a line each.
pub(crate) fn text_in(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(|part| part["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// How many tokens a reply read and wrote, by its `usage`: all of it is read
/// again with the next one.
pub(crate) fn tokens_in(usage: &Value) -> Option<u64> {
    usage["input_tokens"].is_u64().then(|| ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"].iter().filter_map(|part| usage[*part].as_u64()).sum())
}

/// The models in `answer`, Claude Code's to `list_models`. Its "Default" is
/// one of the others, and left out.
fn models_in(answer: &Value) -> Vec<Model> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let model = |model: &Value| Model {
        id: text(&model["value"]),
        model: text(&model["resolvedModel"]),
        efforts: model["supportedEffortLevels"].as_array().into_iter().flatten().map(text).collect(),
        is_older: model["overflow"] == true,
    };
    let mut models: Vec<Model> = answer["models"].as_array().into_iter().flatten().map(model).filter(|model| !model.id.is_empty() && !model.model.is_empty()).collect();
    let named: Vec<String> = models.iter().filter(|model| model.id != "default").map(|model| model.model.clone()).collect();
    models.retain(|model| model.id != "default" || !named.contains(&model.model));
    models
}

/// Calls `hear` with what `line`, one Claude Code wrote, says.
///
/// A line of a kind it does not know says nothing: a later version writes
/// more of them.
pub fn read_line(line: &str, hear: &mut dyn FnMut(AgentEvent)) {
    let Ok(line) = serde_json::from_str::<Value>(line) else { return };
    // A helper's own words (`Task` starts one): its end is heard as the end
    // of the tool that started it.
    if line["parent_tool_use_id"].is_string() {
        return;
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let mut name = |title: &Value| {
        if let Some(title) = title.as_str().map(str::trim).filter(|title| !title.is_empty()) {
            hear(AgentEvent::Named(title.to_string()));
        }
    };
    match (line["type"].as_str().unwrap_or_default(), line["subtype"].as_str().unwrap_or_default()) {
        ("system", "init") => {
            if let Some(id) = line["session_id"].as_str().filter(|id| !id.is_empty()) {
                hear(AgentEvent::ConversationIs(id.to_string()));
            }
            hear(AgentEvent::TurnBegan);
        }
        // All that is at work, each time it changes. One marked `ambient` is
        // no work: a watcher of files.
        ("system", "background_tasks_changed") => {
            let at_work = || line["tasks"].as_array().into_iter().flatten().filter(|task| task["ambient"] != true);
            // `local_bash`, `local_agent`, `remote_agent`, …
            let is_command = |task: &Value| task["task_type"].as_str().is_some_and(|kind| kind.contains("bash") || kind.contains("shell") || kind.starts_with("monitor"));
            let task = |task: &Value| Task { id: text(&task["task_id"]), is_command: is_command(task), what: text(&task["description"]), kind: text(&task["subagent_type"]), ..Task::default() };
            hear(AgentEvent::Background(Background { tasks: at_work().map(task).collect() }));
        }
        ("system", "task_progress") => hear(AgentEvent::TaskDid { id: text(&line["task_id"]), uses: line["usage"]["tool_uses"].as_u64().unwrap_or_default(), last_tool: text(&line["last_tool_name"]) }),
        ("system", "status") => {
            if line["status"] == "compacting" {
                hear(AgentEvent::Compacts);
            } else if line["compact_result"] == "failed" {
                hear(AgentEvent::CompactFailed(text(&line["compact_error"])));
            }
        }
        ("system", "compact_boundary") => {
            // Its `post_tokens` leave out what Claude reads with every
            // message, so they are less than its memory holds (2.1.354).
            hear(AgentEvent::Compacted(line["compact_metadata"]["pre_tokens"].as_u64().unwrap_or_default()));
        }
        ("system", "bridge_state") => match line["state"].as_str() {
            Some("policy_disabled") => hear(AgentEvent::RemoteControl(RemoteNews::Ended)),
            Some("failed") => hear(AgentEvent::RemoteControl(if line["failure_kind"] == "ended_elsewhere" { RemoteNews::Ended } else { RemoteNews::Lost })),
            Some("connected") => hear(AgentEvent::RemoteControl(RemoteNews::Back)),
            _ => {}
        },
        ("system", "session_title_changed") => name(&line["title"]),
        ("control_response", _) => {
            let answer: &Value = &line["response"]["response"];
            match line["response"]["request_id"].as_str() {
                Some(NAME_ID) => name(&answer["title"]),
                Some(SETTINGS_ID) => {
                    let applied: &Value = &answer["applied"];
                    if let Some(model) = applied["model"].as_str() {
                        hear(AgentEvent::AnswersAs(Answerer { model: model.to_string(), effort: applied["effort"].as_str().map(str::to_string) }));
                    }
                }
                Some(CONTEXT_ID) => {
                    if let Some((tokens, room)) = answer["totalTokens"].as_u64().zip(answer["maxTokens"].as_u64()) {
                        hear(AgentEvent::Context(ContextUse { tokens, room: Some(room) }));
                    }
                }
                Some(MODELS_ID) => hear(AgentEvent::Models(models_in(answer))),
                Some(PICK_ID) => hear(AgentEvent::Picked(if line["response"]["subtype"] == "error" { Err(text(&line["response"]["error"])) } else { Ok(()) })),
                Some(STOP_TASK_ID) if line["response"]["subtype"] == "error" => hear(AgentEvent::StopTaskFailed(text(&line["response"]["error"]))),
                Some(REMOTE_ON_ID) => hear(match answer["session_url"].as_str() {
                    Some(page) => AgentEvent::RemoteControl(RemoteNews::Connected(page.to_string())),
                    None => AgentEvent::RemoteControlFailed(text(&line["response"]["error"])),
                }),
                _ => {}
            }
        }
        ("stream_event", _) => {
            let event: &Value = &line["event"];
            if event["content_block"]["type"] == "thinking" {
                hear(AgentEvent::Thinks);
            } else if let Some(words) = event["delta"]["text"].as_str().filter(|words| !words.is_empty()) {
                hear(AgentEvent::Words(words.to_string()));
            }
        }
        ("assistant", _) => {
            for part in line["message"]["content"].as_array().into_iter().flatten() {
                match part["type"].as_str() {
                    Some("text") => hear(AgentEvent::Said(text(&part["text"]))),
                    Some("tool_use") => hear(AgentEvent::Uses(text(&part["id"]), ToolCall { name: text(&part["name"]), input: part["input"].clone() })),
                    _ => {}
                }
            }
            if let Some(tokens) = tokens_in(&line["message"]["usage"]) {
                hear(AgentEvent::ContextNow(tokens));
            }
        }
        ("user", _) => {
            for part in line["message"]["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "tool_result") {
                hear(AgentEvent::Used(text(&part["tool_use_id"]), ToolEnd { text: text_in(&part["content"]), is_error: part["is_error"] == true, result: line["tool_use_result"].clone() }));
            }
            // Words Claude Code itself puts in are marked so, or in brackets
            // ("[Request interrupted by user]"). So is the summary it goes on
            // from, with no mark.
            let words: String = text_in(&line["message"]["content"]);
            if line["origin"]["kind"] == "task-notification" {
                TaskEnd::all_in(&words).into_iter().for_each(|(id, end)| hear(AgentEvent::TaskEnded { id, end }));
            }
            let is_the_persons: bool = line["isSynthetic"] != true && (line["origin"].is_null() || line["origin"]["kind"] == "human") && !words.starts_with(['[', '<']) && !words.starts_with(SUMMARY);
            if is_the_persons && !words.trim().is_empty() {
                hear(AgentEvent::SaidElsewhere(words));
            }
        }
        ("control_request", _) if line["request"]["subtype"] == "can_use_tool" => {
            let asked: &Value = &line["request"];
            hear(AgentEvent::Asks(Question { id: text(&line["request_id"]), call: ToolCall { name: text(&asked["tool_name"]), input: asked["input"].clone() }, about: text(&asked["description"]) }));
        }
        ("control_cancel_request", _) => hear(AgentEvent::AskGone(text(&line["request_id"]))),
        ("result", "success") if line["is_error"] != true => hear(AgentEvent::TurnEnded(None)),
        // What a stop ends in.
        ("result", "error_during_execution") => hear(AgentEvent::TurnEnded(None)),
        ("result", subtype) => {
            let said: String = text_in(&line["result"]);
            let why: String = if said.trim().is_empty() { subtype.replace('_', " ") } else { said };
            hear(AgentEvent::TurnEnded(Some(why)));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(line: Value) -> Vec<AgentEvent> {
        let mut events: Vec<AgentEvent> = Vec::new();
        read_line(&line.to_string(), &mut |event| events.push(event));
        events
    }

    /// A line that says nothing to a chat is passed over: a helper's, one of
    /// a later version's kinds, one that is no JSON.
    #[test]
    fn lines_that_say_nothing_are_passed() {
        assert_eq!(heard(json!({ "type": "assistant", "parent_tool_use_id": "t1", "message": { "content": [{ "type": "text", "text": "a helper" }] } })), []);
        assert_eq!(heard(json!({ "type": "of_a_later_version", "subtype": "x" })), []);
        assert_eq!(heard(json!({ "type": "system", "subtype": "thinking_tokens" })), []);
        let mut events: Vec<AgentEvent> = Vec::new();
        read_line("Warning: no JSON", &mut |event| events.push(event));
        assert_eq!(events, []);
    }

    /// The line that begins a turn says Claude Code's id of the conversation,
    /// when it carries one.
    ///
    /// Red when a chat begun anew (`/clear`) never hears its new id.
    #[test]
    fn a_turn_begins_with_the_id_of_its_conversation() {
        assert_eq!(heard(json!({ "type": "system", "subtype": "init", "session_id": "c-1" })), [AgentEvent::ConversationIs("c-1".to_string()), AgentEvent::TurnBegan]);
        assert_eq!(heard(json!({ "type": "system", "subtype": "init" })), [AgentEvent::TurnBegan], "a line with no id");
    }

    /// A turn that failed says why, in Claude Code's words or by the kind of
    /// its end.
    #[test]
    fn a_turn_that_failed_says_why() {
        assert_eq!(heard(json!({ "type": "result", "subtype": "success", "is_error": false, "result": "done" })), [AgentEvent::TurnEnded(None)]);
        assert_eq!(heard(json!({ "type": "result", "subtype": "success", "is_error": true, "result": "API Error: overloaded" })), [AgentEvent::TurnEnded(Some("API Error: overloaded".to_string()))]);
        assert_eq!(heard(json!({ "type": "result", "subtype": "error_max_turns" })), [AgentEvent::TurnEnded(Some("error max turns".to_string()))]);
    }

    /// What Claude Code 2.1.354 answers when it is asked about itself. A
    /// version that does not know the question answers with an error.
    #[test]
    fn it_says_who_answers_and_how_full_its_memory_is() {
        let answer = |id: &str, answer: Value| heard(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": id, "response": answer } }));
        assert_eq!(answer(SETTINGS_ID, json!({ "effective": { "model": "opus" }, "applied": { "model": "claude-opus-5-6", "effort": "xhigh", "ultracode": false } })), [AgentEvent::AnswersAs(Answerer { model: "claude-opus-5-6".to_string(), effort: Some("xhigh".to_string()) })]);
        assert_eq!(answer(CONTEXT_ID, json!({ "totalTokens": 37176, "maxTokens": 400_000, "percentage": 9, "model": "claude-haiku-5-5" })), [AgentEvent::Context(ContextUse { tokens: 37176, room: Some(400_000) })]);
        assert_eq!((ContextUse { tokens: 37176, room: Some(400_000) }.percent(), ContextUse { tokens: 37176, room: None }.percent()), (Some(9), None));
        assert_eq!(heard(json!({ "type": "control_response", "response": { "subtype": "error", "request_id": CONTEXT_ID, "error": "Unknown request" } })), []);
        let reply = json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Red" }], "usage": { "input_tokens": 2, "cache_creation_input_tokens": 18072, "cache_read_input_tokens": 19102, "output_tokens": 3 } } });
        assert_eq!(heard(reply), [AgentEvent::Said("Red".to_string()), AgentEvent::ContextNow(37179)]);
    }

    /// What 2.1.354 says of its helpers and commands in the background, and the
    /// answers its SDK gives for Remote Control.
    #[test]
    fn it_says_what_is_at_work_and_whether_it_is_reached_from_elsewhere() {
        let tasks = |tasks: Value| heard(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": tasks }));
        let at_work = json!([{ "task_id": "b", "task_type": "local_bash", "description": "Wait" }, { "task_id": "a", "task_type": "local_agent", "subagent_type": "general-purpose" }, { "task_id": "r", "task_type": "remote_agent" }, { "task_id": "w", "task_type": "local_bash", "ambient": true }]);
        let task = |id: &str| Task { id: id.to_string(), ..Task::default() };
        let background = Background { tasks: vec![Task { is_command: true, what: "Wait".to_string(), ..task("b") }, Task { kind: "general-purpose".to_string(), ..task("a") }, task("r")] };
        assert_eq!((background.agents(), background.commands()), (2, 1));
        assert_eq!(tasks(at_work), [AgentEvent::Background(background)]);
        assert_eq!(heard(json!({ "type": "system", "subtype": "task_progress", "task_id": "a", "usage": { "tool_uses": 12 }, "last_tool_name": "Read" })), [AgentEvent::TaskDid { id: "a".to_string(), uses: 12, last_tool: "Read".to_string() }]);
        assert_eq!(tasks(json!([])), [AgentEvent::Background(Background::default())]);
        let started = |name: &str, input: Value, result: Value| TaskStart::of(&ToolCall { name: name.to_string(), input }, &ToolEnd { result, ..ToolEnd::default() });
        let command = started("Bash", json!({ "command": "cargo test" }), json!({ "stdout": "", "backgroundTaskId": "b", "backgroundOutputPath": "/tmp/tasks/b.output" }));
        assert_eq!(command, Some(("b".to_string(), TaskStart { tool: "Bash".to_string(), asked: "cargo test".to_string(), output: Some("/tmp/tasks/b.output".into()) })));
        // Its file stays empty on Windows: Claude Code links it to another.
        let helper = |status: &str| started("Agent", json!({ "prompt": "Look at a" }), json!({ "status": status, "agentId": "a", "outputFile": "/tmp/tasks/a.output" }));
        assert_eq!(helper("async_launched"), Some(("a".to_string(), TaskStart { tool: "Agent".to_string(), asked: "Look at a".to_string(), output: None })));
        let ended = |words: &str| heard(json!({ "type": "user", "origin": { "kind": "task-notification" }, "message": { "content": words } }));
        let note = |id: &str, status: &str| format!("<task-notification>\n<task-id>{id}</task-id>\n<status>{status}</status>\n</task-notification>");
        let end = |id: &str, end: TaskEnd| AgentEvent::TaskEnded { id: id.to_string(), end };
        assert_eq!(ended(&[note("a", "completed"), note("b", "failed"), note("c", "killed")].join("\n")), [end("a", TaskEnd::Worked), end("b", TaskEnd::Failed), end("c", TaskEnd::Stopped)]);
        assert_eq!(ended("<task-notification>\n<task-id>m</task-id>\n<event>a line</event>\n</task-notification>"), [], "a monitor saw something");
        assert_eq!((helper("completed"), started("Bash", json!({ "command": "ls" }), json!({ "stdout": "a" }))), (None, None));

        let on = heard(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": REMOTE_ON_ID, "response": { "session_url": "https://claude.ai/code/s1", "bridge_epoch": 1 } } }));
        assert_eq!(on, [AgentEvent::RemoteControl(RemoteNews::Connected("https://claude.ai/code/s1".to_string()))]);
        let failed = heard(json!({ "type": "control_response", "response": { "subtype": "error", "request_id": REMOTE_ON_ID, "error": "Not signed in" } }));
        assert_eq!(failed, [AgentEvent::RemoteControlFailed("Not signed in".to_string())]);
        let link = |state: Value| heard(state).into_iter().map(|event| if let AgentEvent::RemoteControl(news) = event { news } else { panic!("{event:?}") }).collect::<Vec<_>>();
        assert_eq!(link(json!({ "type": "system", "subtype": "bridge_state", "state": "failed" })), [RemoteNews::Lost]);
        assert_eq!(link(json!({ "type": "system", "subtype": "bridge_state", "state": "failed", "failure_kind": "ended_elsewhere" })), [RemoteNews::Ended]);

        let said = |message: Value| heard(message).len();
        assert_eq!(heard(json!({ "type": "user", "message": { "content": [{ "type": "text", "text": "From my phone" }] } })), [AgentEvent::SaidElsewhere("From my phone".to_string())]);
        assert_eq!(said(json!({ "type": "user", "message": { "content": [{ "type": "text", "text": "[Request interrupted by user]" }] } })), 0);
        assert_eq!(said(json!({ "type": "user", "message": { "content": "This session is being continued from a previous conversation that ran out of context." } })), 0);
        assert_eq!(said(json!({ "type": "user", "origin": { "kind": "task-notification" }, "message": { "content": "A helper ended" } })), 0);
    }

    /// The note of a chat goes from one version of Storvald to the next: one
    /// from before the tasks' names has two counts, and reads them.
    #[test]
    fn what_is_at_work_is_kept_with_its_counts() {
        let old: Background = serde_json::from_value(json!({ "agents": 2, "commands": 1 })).expect("read");
        assert_eq!((old.agents(), old.commands()), (2, 1));
        let background = Background { tasks: vec![Task { id: "a".to_string(), what: "Review".to_string(), since: "14:05".to_string(), start: Some(TaskStart { asked: "Look at a".to_string(), ..TaskStart::default() }), ..Task::default() }] };
        let kept: Value = serde_json::to_value(&background).expect("written");
        assert_eq!((&kept["agents"], &kept["commands"]), (&json!(1), &json!(0)));
        assert_eq!(serde_json::from_value::<Background>(kept).expect("read"), background);
    }

    /// What 2.1.354 answers to `list_models`, `set_model` and
    /// `apply_flag_settings`, and what its SDK says of a chat summed up.
    #[test]
    fn it_says_which_models_there_are_and_when_it_sums_up() {
        let efforts = ["low", "medium", "high", "xhigh", "max"];
        let model = |id: &str, model: &str| json!({ "value": id, "resolvedModel": model, "displayName": "x", "supportsEffort": true, "supportedEffortLevels": efforts });
        let mut older: Value = model("claude-opus-4-1", "claude-opus-4-1-20250805");
        (older["overflow"], older["supportedEffortLevels"]) = (json!(true), Value::Null);
        let answer = |id: &str, answer: Value| heard(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": id, "response": answer } }));
        let offered = |id: &str, model: &str| Model { id: id.to_string(), model: model.to_string(), efforts: efforts.map(str::to_string).to_vec(), is_older: false };
        assert_eq!(
            answer(MODELS_ID, json!({ "models": [model("default", "claude-opus-5-6"), model("opus", "claude-opus-5-6"), model("haiku", "claude-haiku-5-5"), older] })),
            [AgentEvent::Models(vec![offered("opus", "claude-opus-5-6"), offered("haiku", "claude-haiku-5-5"), Model { efforts: Vec::new(), is_older: true, ..offered("claude-opus-4-1", "claude-opus-4-1-20250805") }])]
        );
        let refused = |id: &str| heard(json!({ "type": "control_response", "response": { "subtype": "error", "request_id": id, "error": "Unknown request" } }));
        assert_eq!(refused(MODELS_ID), [AgentEvent::Models(Vec::new())]);
        assert_eq!((answer(STOP_TASK_ID, json!({})), refused(STOP_TASK_ID)), (Vec::new(), vec![AgentEvent::StopTaskFailed("Unknown request".to_string())]));
        assert_eq!((answer(PICK_ID, json!({ "model": "claude-haiku-5-5" })), refused(PICK_ID)), (vec![AgentEvent::Picked(Ok(()))], vec![AgentEvent::Picked(Err("Unknown request".to_string()))]));

        let status = |status: Value| heard(json!({ "type": "system", "subtype": "status", "status": status }));
        assert_eq!((status(json!("compacting")), status(Value::Null), status(json!("requesting"))), (vec![AgentEvent::Compacts], vec![], vec![]));
        assert_eq!(heard(json!({ "type": "system", "subtype": "status", "status": null, "compact_result": "failed", "compact_error": "Too short" })), [AgentEvent::CompactFailed("Too short".to_string())]);
        assert_eq!(heard(json!({ "type": "system", "subtype": "compact_boundary", "compact_metadata": { "trigger": "manual", "pre_tokens": 570_707, "post_tokens": 35_869 } })), [AgentEvent::Compacted(570_707)]);
    }

    /// Red when an answer that comes after the person turned it off turns it on
    /// again, or a lost connection forgets its page.
    #[test]
    fn remote_control_is_what_was_said_last() {
        let page = || "https://claude.ai/code/s1".to_string();
        let mut remote: RemoteControl = RemoteControl::Connecting;
        remote.hear(RemoteNews::Back);
        assert_eq!(remote, RemoteControl::Connecting);
        remote.hear(RemoteNews::Connected(page()));
        remote.hear(RemoteNews::Lost);
        assert_eq!(remote, RemoteControl::Reconnecting(page()));
        remote.hear(RemoteNews::Back);
        assert_eq!(remote, RemoteControl::On(page()));
        remote.hear(RemoteNews::Ended);
        remote.hear(RemoteNews::Connected(page()));
        assert!(remote.is_off());
    }

    #[test]
    fn a_tools_parts_are_one_text() {
        let line = json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "is_error": true, "content": [{ "type": "text", "text": "a" }, { "type": "image" }, { "type": "text", "text": "b" }] }] } });
        assert_eq!(heard(line), [AgentEvent::Used("t".to_string(), ToolEnd { text: "a\nb".to_string(), is_error: true, result: Value::Null })]);
    }
}
