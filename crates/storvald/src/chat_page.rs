//! The page of one chat with Claude Code, in its pane of a project's page:
//! what was said, what Claude asks, and the box the person writes in.
//! Picture: `ui/chat_page.gogo`.
//!
//! The chat itself (`chat`) goes on without it; the page shows what is new at
//! each of its frames. A chat opens at its end, its file read on a thread. No
//! `claude` starts because a chat shows: a new session's starts with the
//! session, an old one's with the first message, or the first press on the
//! line under it that needs one (docs/todo-claude.md/CL29).
//!
//! The words in the box that are not sent wait in a file of the session's
//! folder (`DRAFT_FILE_NAME`): the next start of Storvald has them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use turbodot::gogo::markdown::markdown_words;
use turbodot::gogo::outlines::motion::Seconds;
use turbodot::gogo::{CommandSurface, Key, SurfaceCommands, WholeSizePx};
use turbodot::{FindBar, FindBarEvent, Picture};
use turbodot::prelude::*;

use crate::AppState;
use crate::agent::{Answer, Answerer, Asked, Background, ContextUse, Model, Pick, Question, RemoteControl};
use crate::chat::{Chat, Doing, Look, Message};
use crate::chat_pictures::{self, Pasted, in_markdown};
use crate::chat_text::{answers_as, effort_name, model_name, short_number, time_spent, what_it_would_do};
use crate::claude_anims::{AnimFor, ShownAnim};
use crate::command_effects::PICTURE_TIME;
use crate::code_previews::{CodeOf, CodePreviews, CopyButton};
use crate::cut_text;
use crate::end_in_view::{EndInView, PAST_THE_END};
use crate::file_page::linked_file;
use crate::find_key::{find_in_all_files, go_on_in_all_files, offer_all_files};
use crate::project_page::ProjectPage;
use crate::seconds_ticker::SecondsTicker;
use crate::sessions::chat_path;
use crate::steps::{CLAUDE, group_at};
use crate::open_task::ALL_IT_WROTE;
use crate::steps_sheet::{self, StepsSheet};
use crate::ui::chat_page::{Arrangement, Handler, NAMES, PAGE};
use crate::zoom_parts;

/// How long a page that is made waits for its chat: a short one is read in a
/// millisecond, and the pane opens with its words in it.
const WAIT_FOR_CHAT: Duration = Duration::from_millis(10);

/// The file of the words in the box that are not sent, in the session's
/// folder.
pub const DRAFT_FILE_NAME: &str = "draft.md";

/// How long after a letter the words in the box are written to their file.
///
/// Needed so that typing writes no file at each letter.
///
/// Gotcha: a Storvald that is ended by force within this time loses the
/// letters typed in it.
const KEEP_DRAFT_AFTER_SECS: f32 = 1.0;

/// What Claude does, for the line under a chat. While it thinks or writes, the
/// line has the words of the animation beside it (`ClaudeAnim::caption`), then
/// one of these two.
const THINKING: &str = "Thinking";
const WRITING: &str = "Writing";
const STOPPING: &str = "Stopping…";
const COMPACTING: &str = "Compacting…";
/// While a message waits for it.
const STARTING: &str = "Claude Code is starting…";

/// The title of a question for leave to use a tool.
fn asks_to_use(question: &Question) -> String {
    let about: String = if question.about.trim().is_empty() { String::new() } else { format!(": {}", question.about.trim()) };
    format!("Claude asks to use {}{about}", question.call.name)
}

/// What a screen reader says as `question` comes: `asked` with their choices,
/// or which tool it is about.
fn asked_aloud(question: &Question, asked: &[Asked]) -> String {
    if asked.is_empty() {
        return asks_to_use(question);
    }
    let one = |asked: &Asked| format!("{} {}", asked.question, asked.choices.iter().map(|choice| choice.label.as_str()).collect::<Vec<&str>>().join(", "));
    format!("Claude asks: {}", asked.iter().map(one).collect::<Vec<String>>().join("\n"))
}

/// What the page shows of questions with choices (`ToolCall::asked`).
#[derive(Debug, Default)]
struct Choices {
    asked: Vec<Asked>,
    /// The choices picked for each, by their places.
    picked: Vec<BTreeSet<usize>>,
}

impl Choices {
    fn new(asked: Vec<Asked>) -> Choices {
        Choices { picked: vec![BTreeSet::new(); asked.len()], asked }
    }

    /// Whether a press on a choice answers all that was asked: there is one
    /// question, and one choice to make.
    fn is_one_press(&self) -> bool {
        self.asked.len() == 1 && !self.asked[0].takes_many
    }

    /// Picks the choice `at` of the question `of`, or lets go of it. Where
    /// one is picked, the others let go.
    fn press(&mut self, of: usize, at: usize) {
        let (Some(asked), Some(picked)) = (self.asked.get(of), self.picked.get_mut(of)) else { return };
        let was_picked: bool = picked.contains(&at);
        if !asked.takes_many {
            picked.clear();
        }
        if was_picked {
            picked.remove(&at);
        } else if at < asked.choices.len() {
            picked.insert(at);
        }
    }

    /// The answer to each question: what was picked, and `own`, words the
    /// person wrote, for those with nothing picked. With something picked for
    /// each, `own` joins the last.
    fn words(&self, own: Option<&str>) -> Vec<Option<String>> {
        let picked_words = |(asked, picked): (&Asked, &BTreeSet<usize>)| {
            let labels: Vec<&str> = picked.iter().map(|at| asked.choices[*at].label.as_str()).collect();
            (!labels.is_empty()).then(|| labels.join(", "))
        };
        let mut words: Vec<Option<String>> = self.asked.iter().zip(&self.picked).map(picked_words).collect();
        let Some(own) = own else { return words };
        if words.iter().all(Option::is_some) {
            if let Some(Some(last)) = words.last_mut() {
                last.push_str(&format!(". {own}"));
            }
        } else {
            words.iter_mut().filter(|words| words.is_none()).for_each(|words| *words = Some(own.to_string()));
        }
        words
    }

    /// The rows of the list: each question, and its choices under it. A
    /// choice's key is `<question>/<choice>`, by their places.
    fn rows(&self) -> Vec<Item> {
        let text = |name: &str, text: &str| (name.to_string(), ItemValue::Str(text.to_string()));
        let mut rows: Vec<Item> = Vec::new();
        for (of, (asked, picked)) in self.asked.iter().zip(&self.picked).enumerate() {
            rows.push(Item::Record(vec![text("key", &of.to_string()), text("type", "question"), text("title", asked.question.trim())]));
            rows.extend(asked.choices.iter().enumerate().map(|(at, choice)| {
                let row_type: &str = if picked.contains(&at) { "picked" } else { "choice" };
                let about_shows: &str = if choice.about.trim().is_empty() { "gone" } else { "visible" };
                Item::Record(vec![text("key", &format!("{of}/{at}")), text("type", row_type), text("title", choice.label.trim()), text("about", choice.about.trim()), text("about_shows", about_shows), ("corner".to_string(), ItemValue::Len(if asked.takes_many { Epx(3.0) } else { Epx(8.0) }))])
            }));
        }
        rows
    }
}

/// What a thread read of the chat: its words, and how many bytes of the
/// chat's Markdown they are.
type ReadChat = (ReadText, usize);

/// The page of one chat.
pub struct ChatPage {
    /// The project's folder, and the session's folder's name in it.
    folder: PathBuf,
    session: String,
    /// `None` before the page is loaded.
    chat: Option<Arc<Chat>>,
    zoom: PageZoom,
    reading: Option<Receiver<ReadChat>>,
    /// How much of the chat's Markdown the Document has.
    shown: usize,
    /// What the page shows beside it.
    look: Look,
    /// The line under the message shows.
    has_line: bool,
    /// What Claude asks with choices; nothing asked while it asks none.
    choices: Choices,
    end: EndInView,
    /// The box to write in takes the keyboard after the next layout.
    is_keyboard_due: bool,
    /// The pictures of the message that is written now, pasted or dropped.
    pasted: Pasted,
    /// One a thread writes to its file: its path, or why it could not.
    pasting: Vec<Receiver<Result<String, String>>>,
    /// The person sent the message before they were written.
    is_send_due: bool,
    /// A picture lies over the chat (`show_large`).
    is_large_shown: bool,
    /// Esc was pressed once while Claude works: the next one stops it
    /// (`ask_to_stop`).
    is_stop_asked: bool,
    /// The person pressed the model's button before Claude Code said which
    /// models there are: their list opens once it did.
    is_model_list_due: bool,
    /// The words of the box as their file has them (`DRAFT_FILE_NAME`).
    /// Empty: there is no file.
    kept_draft: String,
    /// The box changed: its words are written to their file after this time.
    keep_draft_in_secs: Option<f32>,
    /// The animation beside what Claude does.
    anim: ShownAnim,
    /// How much of the text of `talk`, at its end, is the line of the steps since
    /// the last words (`Look::in_use`): the next one takes its place.
    in_use_bytes: usize,
    /// The steps of a group, or what works beside Claude, over the talk.
    sheet: StepsSheet,
    /// The seconds that the line under the chat says something has taken.
    seconds_said: u64,
    /// Wakes the window each second while the line of the steps counts: no
    /// animation keeps the frames coming beside it. While an effect plays there,
    /// at each of its pictures.
    ticker: Option<SecondsTicker>,
    /// What the chat heard last of whether this page plays effects. `None`:
    /// nothing yet, and it has what an earlier page of it said.
    has_effects: Option<bool>,
    /// The number of the picture of `Look::effect` that shows.
    effect_picture: u128,
    /// The most room the Document `talk` takes, as written on it last
    /// (`after_layout`).
    talk_room: Epx,
    /// How far the line that says what Claude does is moved down from the foot
    /// of `talk`, as written on it last (`after_layout`).
    line_moved_down: Epx,
    /// The "Copy" beside a block of code.
    copy: CopyButton,
    /// What the blocks of gogo code draw, once "Preview" is pressed.
    previews: CodePreviews,
    /// Finds words in what was said (Ctrl+F).
    find: FindBar,
}

impl ChatPage {
    /// The page of the chat of the session in the folder `session` of the
    /// project in `folder`. `is_keyboard_due`: the person opened it, and
    /// writes next.
    pub fn new(folder: PathBuf, session: String, is_keyboard_due: bool) -> ChatPage {
        let previews: CodePreviews = CodePreviews::new(NAMES.talk, CodeOf::Project { folder: folder.clone(), near: "ui".to_string() });
        ChatPage { folder, session, chat: None, zoom: PageZoom::new(zoom_parts::AI_SESSIONS), reading: None, shown: 0, look: Look::default(), has_line: false, choices: Choices::default(), end: EndInView::default(), is_keyboard_due, pasted: Pasted::default(), pasting: Vec::new(), is_send_due: false, is_large_shown: false, is_stop_asked: false, is_model_list_due: false, kept_draft: String::new(), keep_draft_in_secs: None, anim: ShownAnim::seeded_by_os(), in_use_bytes: 0, sheet: StepsSheet::default(), seconds_said: 0, ticker: None, has_effects: None, effect_picture: 0, talk_room: Epx::ZERO, line_moved_down: Epx::ZERO, copy: CopyButton::default(), previews, find: FindBar::new(NAMES.find) }
    }

    /// Writes the words in the box to their file in the session's folder, and
    /// deletes the file of an empty box. Does nothing when the file has them.
    ///
    /// Needed because a message can take minutes to write, and Storvald may
    /// end meanwhile: for an update, with the PC, or by force. The person
    /// found an empty box at the next start.
    ///
    /// Gotcha: keeps the words alone. The pictures are kept as each is added
    /// (`Pasted`).
    ///
    /// WARNING: writes a file. Call when the typing rests
    /// (`KEEP_DRAFT_AFTER_SECS`) or the page goes, never at each letter.
    fn keep_draft(&mut self, host: &Host<AppState>) {
        self.keep_draft_in_secs = None;
        let Some(chat) = &self.chat else { return };
        let words: &str = host.ui.text_of(NAMES.prompt).unwrap_or_default();
        // A session that was deleted gets no folder again for its words.
        if words == self.kept_draft || !chat.folder().is_dir() {
            return;
        }
        let file: PathBuf = chat.folder().join(DRAFT_FILE_NAME);
        let is_kept: bool = if words.is_empty() { std::fs::remove_file(&file).is_ok() || !file.exists() } else { turbodot::write_whole(&file, words).is_ok() };
        // Not kept: the disk is full, or another program holds the file. The
        // next change of the box tries again.
        if is_kept {
            self.kept_draft = words.to_string();
        }
    }

    /// Puts the words an earlier page of this chat kept back into the box
    /// (`keep_draft`).
    fn bring_draft_back(&mut self, host: &mut Host<AppState>, chat: &Chat) {
        let draft: String = std::fs::read_to_string(chat.folder().join(DRAFT_FILE_NAME)).unwrap_or_default();
        if !draft.is_empty() {
            host.ui.set_text(NAMES.prompt, &draft);
            self.kept_draft = draft;
        }
    }

    /// Takes the keyboard: the chat's pane was picked. What of the page has
    /// it keeps it, else the box to write in takes it.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        let node: NodeId = host.ui.input.focused().unwrap_or(NAMES.prompt);
        host.focus(node);
    }

    /// Whether nothing was said in the chat, and no message is begun.
    pub fn is_unused(&self, host: &Host<AppState>) -> bool {
        let is_box_empty: bool = host.ui.text_of(NAMES.prompt).unwrap_or_default().is_empty() && self.pasted.is_empty() && self.pasting.is_empty();
        is_box_empty && self.look.queued.is_empty() && self.reading.is_none() && self.shown == 0
    }

    /// Whether what was said is still being read.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Shows what a thread read, waiting for it no longer than `wait`, at its
    /// end.
    fn take_read(&mut self, host: &mut Host<AppState>, wait: Duration) {
        let Some(reading) = &self.reading else { return };
        match reading.recv_timeout(wait) {
            Ok((text, bytes)) => {
                host.ui.set_read_text(NAMES.talk, text);
                host.ui.set_scroll(NAMES.talk, PAST_THE_END);
                self.shown = bytes;
            }
            Err(RecvTimeoutError::Timeout) => return,
            // The OS had no thread to give: all of it comes as news.
            Err(RecvTimeoutError::Disconnected) => {}
        }
        self.reading = None;
    }

    /// Shows what is new in the chat.
    fn follow(&mut self, host: &mut Host<AppState>) {
        if self.reading.is_some() {
            return;
        }
        let Some(chat) = self.chat.clone() else { return };
        self.take_given_back(host, &chat);
        let has_effects: bool = host.ui.runtime.plays_other_anims();
        if self.has_effects.replace(has_effects) != Some(has_effects) {
            chat.set_has_effects(has_effects);
        }
        for said in chat.take_unheard() {
            host.platform.announce(&markdown_words(&said));
        }
        if self.is_model_list_due && chat.models().is_some() {
            self.show_models(host, &chat);
        }
        let mut look: Look = chat.look(self.shown);
        // Nobody says them any more: the start failed.
        self.is_model_list_due &= look.is_running;
        let more: String = std::mem::take(&mut look.more);
        if !more.is_empty() || look.in_use != self.look.in_use {
            self.shown += more.len();
            let in_use: &str = look.in_use.as_deref().unwrap_or_default();
            host.ui.replace_markdown_end(NAMES.talk, self.in_use_bytes, &format!("{more}{in_use}"));
            self.in_use_bytes = in_use.len();
            self.find.text_changed();
        }
        self.sheet.follow(host, &chat, &self.folder, &look.background);
        host.ui.set_visible(NAMES.nothing_said, self.shown == 0 && self.in_use_bytes == 0);
        self.end.keep(host.ui, NAMES.talk, !more.is_empty() || look != self.look);
        host.ui.set_visible(NAMES.to_end, self.end.has_gone_back());
        if look == self.look {
            return;
        }
        // Its program ended with something left to say to it: another says it.
        if !look.queued.is_empty() && !look.is_running {
            self.start(host, &chat);
        }
        // Steps have a ring of their own, and no animation: the one of this turn
        // goes on after them from where it was.
        let anim_for: Option<AnimFor> = match look.doing {
            Doing::Nothing | Doing::Starting => None,
            Doing::Compacting { .. } => Some(AnimFor::Compacting),
            Doing::Thinking { .. } | Doing::Writing { .. } | Doing::Uses { .. } | Doing::Stopping { .. } => Some(AnimFor::Work),
        };
        if self.anim.show_for(anim_for) {
            ChatPage::show_picture(host, &self.anim);
        }
        self.seconds_said = ChatPage::show_doing(host, &self.anim, &look.doing, &look.background);
        let ticks: Option<(Instant, Duration)> = match &look.effect {
            Some(effect) => Some((effect.since, PICTURE_TIME)),
            None => look.doing.since().filter(|_| !ChatPage::is_beside_anim(&look.doing)).map(|since| (since, Duration::from_secs(1))),
        };
        if self.ticker.as_ref().map(SecondsTicker::since_and_step) != ticks {
            self.ticker = ticks.map(|(since, step)| SecondsTicker::start_each(host.waker(), since, step));
        }
        if look.queued != self.look.queued {
            ChatPage::show_queued(host, chat.folder(), &look.queued);
        }
        host.ui.set_visible(NAMES.stop, look.is_working);
        // The turn is over, or "Stop" was pressed: nothing is left to ask.
        if !look.is_working || matches!(look.doing, Doing::Stopping { .. }) {
            self.ask_to_stop(host, false);
        }
        if look.question != self.look.question {
            self.show_question(host, look.question.as_ref());
        }
        // A new program says who answers in its first second: the line comes
        // whole then.
        let has_line = |look: &Look| look.answerer.is_some() || !look.is_running;
        let (is_there, was_there): (bool, bool) = (has_line(&look), self.has_line);
        self.has_line = is_there;
        if (is_there, &look.answerer, look.context) != (was_there, &self.look.answerer, self.look.context) {
            ChatPage::show_about_claude(host, is_there, look.answerer.as_deref(), look.context);
        }
        if (is_there, &look.background) != (was_there, &self.look.background) {
            ChatPage::show_background(host, is_there, &look.background);
            self.sheet.tasks_changed(host, &look.background);
        }
        if (is_there, &look.remote_control) != (was_there, &self.look.remote_control) {
            ChatPage::show_remote_control(host, is_there, &look.remote_control);
        }
        if look.trouble != self.look.trouble {
            ChatPage::say(host, NAMES.problem, &look.trouble);
        }
        let more: String = if look.more_questions > 0 { format!("and {} more", look.more_questions) } else { String::new() };
        host.ui.set_text(NAMES.more_questions, &more);
        self.look = look;
    }

    /// Shows the messages that are queued, a row each. `folder`: the session's,
    /// where their pictures are.
    fn show_queued(host: &mut Host<AppState>, folder: &Path, queued: &[Message]) {
        let row = |(at, message): (usize, &Message)| {
            let spoken: String = in_a_line(message);
            let pictures_show: &str = if message.pictures.is_empty() { "gone" } else { "visible" };
            Item::Record([("id", at.to_string()), ("edit_name", format!("Edit {spoken}")), ("remove_name", format!("Remove {spoken}")), ("words", words_in_a_line(message)), ("pictures_show", pictures_show.to_string())].map(|(field, text)| (field.to_string(), ItemValue::Str(text))).to_vec())
        };
        host.ui.set_items(NAMES.queued, &queued.iter().enumerate().map(row).collect::<Vec<_>>()).expect("each message has a place of its own");
        for (row, message) in host.ui.rows(NAMES.queued).into_iter().zip(queued) {
            let pictures: Vec<String> = message.pictures.iter().map(|path| in_markdown(folder, path)).collect();
            host.ui.set_markdown(NAMES.queued.at(row).queued_pictures, &pictures.join(" "));
        }
        host.ui.set_visible(NAMES.queued_list, !queued.is_empty());
    }

    /// Shows which Claude answers, and how full its memory of the chat is: in
    /// percent, or in tokens where nobody said yet how many it holds.
    /// `is_there`: the line under the message shows.
    fn show_about_claude(host: &mut Host<AppState>, is_there: bool, answerer: Option<&Answerer>, context: Option<ContextUse>) {
        /// From here on, in percent, Claude is about to sum the chat up and
        /// forget the rest: the number has the warning's color.
        const NEARLY_FULL: u64 = 80;
        host.ui.set_text(NAMES.model, &answerer.map_or_else(|| "Model".to_string(), answers_as));
        host.ui.set_visible(NAMES.model, is_there);
        let words: String = context.map_or_else(String::new, |context| context.percent().map_or_else(|| format!("Context {}", short_number(context.tokens)), |percent| format!("Context {percent}%")));
        let is_nearly_full: bool = context.and_then(ContextUse::percent).is_some_and(|percent| percent >= NEARLY_FULL);
        host.ui.set_visible(NAMES.context, is_there && context.is_some());
        ChatPage::say(host, NAMES.context_use, if is_nearly_full { "" } else { &words });
        ChatPage::say(host, NAMES.context_nearly_full, if is_nearly_full { &words } else { "" });
    }

    /// Shows how many agents work in the background, and how many tasks when there
    /// are any. `is_there`: as `show_about_claude` has it.
    fn show_background(host: &mut Host<AppState>, is_there: bool, background: &Background) {
        let tasks: String = if background.commands() > 0 { format!(" · Tasks: {}", background.commands()) } else { String::new() };
        host.ui.set_text(NAMES.agents_count, &format!("Agents: {}{tasks}", background.agents()));
        host.ui.set_visible(NAMES.agents, is_there);
        host.ui.set_visible(NAMES.agents_rest, background.is_none());
        host.ui.set_visible(NAMES.agents_work, !background.is_none());
    }

    /// Opens the list of the models and of how hard the one that answers can
    /// think. Before Claude Code said which there are, on this PC or since its
    /// start, that starts it, and the list opens once it did
    /// (`is_model_list_due`).
    fn show_models(&mut self, host: &mut Host<AppState>, chat: &Arc<Chat>) {
        self.is_model_list_due = false;
        let models: Vec<Model> = match chat.models() {
            Some(models) if models.is_empty() => {
                return ChatPage::say(host, NAMES.problem, "This Claude Code does not say which models it has. Update it: run \u{201C}claude update\u{201D} in a terminal.");
            }
            Some(models) => models,
            None => {
                self.is_model_list_due = self.start(host, chat);
                return;
            }
        };
        let answerer: Option<Arc<Answerer>> = chat.look(self.shown).answerer;
        let is_now = |model: &Model| answerer.as_ref().is_some_and(|answerer| answerer.model == model.model);
        let row = |id: &str, title: String, is_picked: bool| Item::Record(vec![("id".to_string(), ItemValue::Str(id.to_string())), ("title".to_string(), ItemValue::Str(title)), ("is_picked".to_string(), ItemValue::Bool(is_picked))]);
        // An older one shows while it answers.
        let rows: Vec<Item> = models.iter().filter(|model| !model.is_older || is_now(model)).map(|model| row(&model.id, model_name(&model.model), is_now(model))).collect();
        let effort: Option<&str> = answerer.as_ref().and_then(|answerer| answerer.effort.as_deref());
        let efforts: Vec<Item> = models.iter().find(|model| is_now(model)).into_iter().flat_map(|model| &model.efforts).map(|word| row(word, effort_name(word), effort == Some(word))).collect();
        host.ui.set_items(NAMES.models, &rows).expect("each model has an id of its own");
        host.ui.set_items(NAMES.efforts, &efforts).expect("each effort has a word of its own");
        host.ui.set_visible(NAMES.effort_line, !efforts.is_empty());
        host.ui.set_visible(NAMES.effort_head, !efforts.is_empty());
        host.ui.open_menu(NAMES.model);
    }

    /// Has `pick` answer from the next words on.
    fn pick(&mut self, host: &mut Host<AppState>, pick: &Pick) {
        self.keep_open(host);
        let Some(chat) = &self.chat else { return };
        ChatPage::say(host, NAMES.problem, &chat.pick(pick).err().unwrap_or_default());
        self.follow(host);
        host.focus(NAMES.prompt);
    }

    /// Shows whether Remote Control is on. `is_there`: as `show_background` has
    /// it.
    fn show_remote_control(host: &mut Host<AppState>, is_there: bool, remote_control: &RemoteControl) {
        let (state, is_on): (&str, bool) = match remote_control {
            RemoteControl::Off => ("", false),
            RemoteControl::Connecting => ("Connecting…", false),
            RemoteControl::On(_) => ("", true),
            RemoteControl::Reconnecting(_) => ("Reconnecting…", true),
        };
        host.ui.set_visible(NAMES.remote, is_there);
        host.ui.set_visible(NAMES.remote_name, !is_on);
        host.ui.set_visible(NAMES.remote_link, is_on);
        ChatPage::say(host, NAMES.remote_state, state);
        host.ui.set_checked(NAMES.remote_control.root, !remote_control.is_off());
    }

    /// Puts the picture of `shown`'s animation on the Image beside what
    /// Claude does, which plays it from its start (`is_playing=` in the page's
    /// file).
    ///
    /// Needed apart from showing the Image: hidden under a tool in use, the
    /// animation stands, and goes on from there when the Image shows again.
    fn show_picture(host: &mut Host<AppState>, shown: &ShownAnim) {
        if let Some(anim) = shown.anim() {
            host.ui.runtime.set_prop(NAMES.claude_anim, prop::SOURCE, anim.picture);
        }
    }

    /// Has the effect beside a command drawn again when it is time for its next
    /// picture.
    fn play_effect(&mut self, host: &mut Host<AppState>) {
        let Some(effect) = &self.look.effect else { return };
        let picture: u128 = effect.picture_at(Instant::now());
        if std::mem::replace(&mut self.effect_picture, picture) == picture {
            return;
        }
        // One line has an effect: that of the steps since the last words.
        if let Some(row) = host.ui.rows_in_view(NAMES.talk_tool_effect_bullet).first().copied() {
            host.ui.surface_changed(NAMES.talk_tool_effect_bullet.at(row).effect);
        }
    }

    /// Whether the animation shows beside what Claude does: not under a tool in
    /// use, and not while Claude does nothing.
    fn is_beside_anim(doing: &Doing) -> bool {
        matches!(doing, Doing::Thinking { .. } | Doing::Writing { .. } | Doing::Compacting { .. } | Doing::Stopping { .. })
    }

    /// Says what Claude does on the line under the chat, which takes no
    /// room while Claude does nothing: beside the animation, or in words alone
    /// while a program starts. While Claude thinks or writes, the words are the
    /// animation's, and which of the two it does comes after them. Last, how
    /// long that has taken (`Doing::since`), from the first second on. Under
    /// steps that run it says nothing: their own line says what runs, and for how
    /// long.
    ///
    /// What works beside Claude (`background`) is on that line too, and stays
    /// there alone once Claude's turn is over.
    ///
    /// Returns the seconds the line says, 0 with no time.
    fn show_doing(host: &mut Host<AppState>, shown: &ShownAnim, doing: &Doing, background: &Background) -> u64 {
        let caption: &str = shown.anim().map_or("", |anim| anim.caption);
        let (words, step): (&str, &str) = match doing {
            Doing::Nothing => ("", ""),
            Doing::Starting => (STARTING, ""),
            Doing::Thinking { .. } => (caption, THINKING),
            Doing::Writing { .. } => (caption, WRITING),
            Doing::Uses { .. } => ("", ""),
            Doing::Compacting { .. } => (COMPACTING, ""),
            Doing::Stopping { .. } => (STOPPING, ""),
        };
        let is_beside_anim: bool = ChatPage::is_beside_anim(doing);
        host.ui.set_visible(NAMES.claude_anim, is_beside_anim);
        ChatPage::say(host, NAMES.doing_beside_anim, if is_beside_anim { words } else { "" });
        // No room of its own under steps that run.
        host.ui.set_visible(NAMES.doing_step_line, is_beside_anim);
        ChatPage::say(host, NAMES.doing_step, step);
        ChatPage::say(host, NAMES.doing, if is_beside_anim { "" } else { words });
        let seconds: u64 = doing.since().filter(|_| is_beside_anim).map_or(0, |since| since.elapsed().as_secs());
        let time: String = if seconds == 0 { String::new() } else { time_spent(seconds) };
        ChatPage::say(host, NAMES.doing_beside_anim_time, &time);
        ChatPage::say(host, NAMES.tasks_line, &background.in_words().map_or_else(String::new, |words| format!("{words} ›")));
        host.ui.runtime.go(if *doing == Doing::Nothing && background.is_none() { Arrangement::Base } else { Arrangement::Working });
        seconds
    }

    /// Writes `words` on the Label `label`, which takes no room with none.
    fn say(host: &mut Host<AppState>, label: NodeId, words: &str) {
        host.ui.set_text(label, words);
        host.ui.set_visible(label, !words.is_empty());
    }

    /// Shows what Claude asks, or takes it away.
    fn show_question(&mut self, host: &mut Host<AppState>, question: Option<&Question>) {
        host.ui.set_visible(NAMES.question, question.is_some());
        // Shown, its animation plays (`is_playing=` in the page's file).
        host.ui.set_visible(NAMES.needs_you, question.is_some());
        self.choices = Choices::new(question.map(|question| question.call.asked()).unwrap_or_default());
        let Some(question) = question else { return };
        host.platform.announce(&asked_aloud(question, &self.choices.asked));
        let has_choices: bool = !self.choices.asked.is_empty();
        host.ui.set_visible(NAMES.question_detail, !has_choices);
        host.ui.set_visible(NAMES.permission_buttons, !has_choices);
        host.ui.set_visible(NAMES.choices, has_choices);
        host.ui.set_visible(NAMES.choice_buttons, has_choices);
        if has_choices {
            host.ui.set_text(NAMES.question_title, "Claude asks");
            host.ui.set_visible(NAMES.answer, !self.choices.is_one_press());
            self.show_choices(host);
            host.ui.set_scroll(NAMES.choices, PointEpx::ZERO);
            return;
        }
        host.ui.set_text(NAMES.question_title, &asks_to_use(question));
        host.ui.set_markdown(NAMES.question_detail, &what_it_would_do(&question.call, &self.folder));
        host.ui.set_scroll(NAMES.question_detail, PointEpx::ZERO);
    }

    /// Shows the questions with the choices as they are picked.
    fn show_choices(&self, host: &mut Host<AppState>) {
        host.ui.set_items(NAMES.choice_rows, &self.choices.rows()).expect("each question and choice has a place of its own");
    }

    /// Answers what Claude asks. The box to write in has the keyboard after
    /// it: the person says more there, or nothing.
    fn answer(&self, host: &mut Host<AppState>, answer: &Answer) {
        self.keep_open(host);
        if let (Some(chat), Some(question)) = (&self.chat, &self.look.question) {
            chat.answer(&question.id, answer);
        }
        host.focus(NAMES.prompt);
    }

    /// Keeps the chat's tab: no other takes its place from now on.
    ///
    /// Needed because a press on a session's row opens it as a file that is
    /// looked at, and what is typed here must not go with the next press.
    fn keep_open(&self, host: &mut Host<AppState>) {
        let path: String = chat_path(&self.session);
        // Its own project keeps it: in another project's page it is a guest.
        ProjectPage::with_project_page(host, &self.folder, |project, host| project.keep_file(host, &path));
    }

    /// Starts the chat's program when it does not run, and says why when there
    /// is none (`AppState::start_chat`). Returns whether it runs, or is about
    /// to.
    fn start(&mut self, host: &mut Host<AppState>, chat: &Arc<Chat>) -> bool {
        let was_running: bool = chat.is_running();
        let started: Result<(), String> = host.app.start_chat(chat);
        ChatPage::say(host, NAMES.problem, started.as_ref().err().map(String::as_str).unwrap_or_default());
        // The chat forgot what went wrong before: the same again shows again.
        if started.is_ok() && !was_running {
            self.look.trouble.clear();
        }
        started.is_ok()
    }

    /// Puts what was sent and Claude never had back into the box, before what
    /// was typed since, and its pictures over it (`Chat::given_back`).
    fn take_given_back(&mut self, host: &mut Host<AppState>, chat: &Chat) {
        let message: Message = chat.given_back();
        if message.is_empty() {
            return;
        }
        self.put_in_box(host, &message);
        chat.forget_given_back(&message);
    }

    /// Puts `message` into the box, its words before what is typed there, and
    /// its pictures over it.
    fn put_in_box(&mut self, host: &mut Host<AppState>, message: &Message) {
        if !message.words.is_empty() {
            let typed: &str = host.ui.text_of(NAMES.prompt).unwrap_or_default();
            let words: String = if typed.is_empty() { message.words.clone() } else { format!("{}\n\n{typed}", message.words) };
            host.ui.set_text(NAMES.prompt, &words);
            // At once: the chat does not keep them any more.
            self.keep_draft(host);
        }
        if !message.pictures.is_empty() {
            message.pictures.iter().for_each(|picture| self.pasted.add(picture.clone()));
            self.show_pasted(host);
        }
    }

    /// Has the picture `read` gives go with the message, from a file a thread
    /// writes.
    fn add_picture(&mut self, host: &mut Host<AppState>, read: impl FnOnce() -> Result<Picture, String> + Send + 'static) {
        let Some(chat) = self.chat.clone() else { return };
        self.keep_open(host);
        ChatPage::say(host, NAMES.problem, "");
        let (to_page, of_thread) = mpsc::channel();
        // An error: the OS has no thread to give, and the picture is lost.
        let _ = std::thread::Builder::new().name("storvald-picture".to_string()).spawn(move || {
            let kept: Result<String, String> = read().and_then(|picture| chat_pictures::keep(picture, chat.folder()));
            // The page is gone: nothing sends it.
            if let Err(mpsc::SendError(Ok(path))) = to_page.send(kept) {
                let _ = std::fs::remove_file(chat.folder().join(path));
            }
        });
        self.pasting.push(of_thread);
    }

    /// Shows the picture at `path` in the session's folder over the whole chat,
    /// as large as it is, or as the pane. One that is gone from the disk shows
    /// nothing.
    fn show_large(&mut self, host: &mut Host<AppState>, path: &str) {
        let Some(chat) = &self.chat else { return };
        match chat_pictures::read(&chat.folder().join(path)) {
            Ok(picture) => {
                let size = WholeSizePx { w: picture.width, h: picture.height };
                host.ui.runtime.set_prop(NAMES.large_picture, prop::MAX_WIDTH, Epx(size.w as f32));
                host.ui.runtime.set_prop(NAMES.large_picture, prop::MAX_HEIGHT, Epx(size.h as f32));
                host.ui.set_picture(NAMES.large_picture, size, picture.pixels.Bytes.into_vec());
                host.ui.set_visible(NAMES.large, true);
                self.is_large_shown = true;
                host.focus(NAMES.large);
            }
            Err(why) => ChatPage::say(host, NAMES.problem, &why),
        }
    }

    fn close_large(&mut self, host: &mut Host<AppState>) {
        self.is_large_shown = false;
        host.ui.set_visible(NAMES.large, false);
        host.focus(NAMES.prompt);
    }

    /// Shows "Press Esc again to stop, any other key to dismiss" (`is_on`), or
    /// takes it away.
    ///
    /// Needed because Esc is pressed by mistake: it closes so much else, and
    /// what Claude was at is lost when it stops.
    fn ask_to_stop(&mut self, host: &mut Host<AppState>, is_on: bool) {
        if self.is_stop_asked == is_on {
            return;
        }
        self.is_stop_asked = is_on;
        host.ui.set_visible(NAMES.stop_asked, is_on);
        // The next key, whichever it is, comes to `shortcut`.
        host.ui.hear_every_key_first(is_on);
        if is_on {
            let asked: String = host.ui.text_of(NAMES.stop_asked).unwrap_or_default().to_string();
            host.platform.announce(&asked);
        }
    }

    /// Takes in the pictures that were written to their files, and shows them
    /// above the box. The message goes once all are there, when it was sent.
    fn take_pasted(&mut self, host: &mut Host<AppState>) {
        if self.pasting.is_empty() {
            return;
        }
        let mut news: Vec<Result<String, String>> = Vec::new();
        self.pasting.retain(|pasting| match pasting.try_recv() {
            Ok(kept) => {
                news.push(kept);
                false
            }
            Err(why) => why == TryRecvError::Empty,
        });
        for kept in news {
            match kept {
                Ok(path) => self.pasted.add(path),
                Err(why) => ChatPage::say(host, NAMES.problem, &why),
            }
        }
        self.show_pasted(host);
        if self.pasting.is_empty() && std::mem::take(&mut self.is_send_due) {
            self.send(host);
        }
    }

    fn show_pasted(&self, host: &mut Host<AppState>) {
        host.ui.set_markdown(NAMES.pasted, &self.pasted.markdown());
        host.ui.set_visible(NAMES.pasted, !self.pasted.is_empty());
    }

    /// Opens what a link to `address` leads to: a file in a pane of its own, at
    /// the line the link names, and all that a tool wrote in a pane beside the
    /// chat. A web page opens in the browser (TurboDot).
    fn open_file(&self, host: &mut Host<AppState>, address: &str) {
        if turbodot::is_web_or_mail(address) || cut_text::open_beside(host, &self.folder, &self.session, &chat_path(&self.session), address) {
            return;
        }
        let line: Option<u32> = address.rsplit_once("#L").and_then(|(_, line)| line.parse().ok());
        if let Some(path) = linked_file("", address) {
            // The page the chat is in opens the file, a guest's too: a file of
            // the chat's own project.
            let of: &Path = &self.folder;
            host.with_parent_page(|project: &mut ProjectPage, host| match line {
                Some(line) => project.open_at_of(host, of, &path, line),
                None => project.open_link_of(host, of, &path),
            });
        }
    }

    /// Says what is in the box, and empties it. While Claude asks a question
    /// with choices, the words are the answer. A chat whose program does not
    /// run starts it first; when that cannot be, the words stay in the box, or
    /// come back to it (`take_given_back`).
    fn send(&mut self, host: &mut Host<AppState>) {
        let words: String = host.ui.text_of(NAMES.prompt).unwrap_or_default().trim().to_string();
        if !self.pasting.is_empty() {
            self.is_send_due = true;
            return;
        }
        let Some(chat) = self.chat.clone().filter(|_| !words.is_empty() || (!self.pasted.is_empty() && self.choices.asked.is_empty())) else { return };
        if !self.choices.asked.is_empty() {
            self.answer(host, &Answer::Words(self.choices.words(Some(&words))));
            host.ui.set_text(NAMES.prompt, "");
            self.keep_draft(host);
            return;
        }
        if self.start(host, &chat) {
            chat.say(Message { words, pictures: self.pasted.paths().to_vec() });
            self.pasted.forget();
            host.ui.set_text(NAMES.prompt, "");
            // At once: words that were sent must not come back at the next start.
            self.keep_draft(host);
            self.show_pasted(host);
            // What is said shows: it is at the end.
            host.ui.set_scroll(NAMES.talk, PAST_THE_END);
            self.follow(host);
        }
    }
}

impl Page<AppState> for ChatPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Has a thread read what was said: the chat's file, or what is kept of a
    /// chat that runs.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        let chat: Arc<Chat> = host.app.chat(&self.folder, &self.session);
        chat.set_has_page(true);
        self.pasted = Pasted::kept_in(chat.folder().to_path_buf());
        self.show_pasted(host);
        let (to_page, of_thread) = mpsc::channel();
        let (of_chat, reader): (Arc<Chat>, TextReader) = (chat.clone(), host.ui.text_reader(NAMES.talk));
        // An error: the OS has no thread to give, and the page hears that the
        // read ended with nothing.
        let _ = std::thread::Builder::new().name("storvald-chat".to_string()).spawn(move || {
            let markdown: String = of_chat.load();
            let bytes: usize = markdown.len();
            // An error: the page is gone.
            let _ = to_page.send((reader.read_markdown(markdown), bytes));
        });
        self.reading = Some(of_thread);
        self.bring_draft_back(host, &chat);
        self.chat = Some(chat);
        self.take_read(host, WAIT_FOR_CHAT);
        self.follow(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        self.zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.chat]);
    }

    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        self.zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.chat]);
        self.take_read(host, Duration::ZERO);
        self.take_pasted(host);
        self.follow(host);
        // The animation's time counts while it shows, the line's on the
        // clock: the line says each new second. Those of tools are in the
        // chat's look (`Chat::look`).
        let is_anim_new: bool = ChatPage::is_beside_anim(&self.look.doing) && self.anim.advance(Seconds(dt_sec));
        if is_anim_new {
            ChatPage::show_picture(host, &self.anim);
        }
        let is_second_new: bool = self.look.doing.since().filter(|_| ChatPage::is_beside_anim(&self.look.doing)).is_some_and(|since| since.elapsed().as_secs() != self.seconds_said);
        if is_anim_new || is_second_new {
            self.seconds_said = ChatPage::show_doing(host, &self.anim, &self.look.doing, &self.look.background);
        }
        self.play_effect(host);
        if let Some(ticker) = &self.ticker {
            ticker.seen();
        }
        self.copy.follow(host, dt_sec);
        self.previews.follow(host);
        if let Some(secs) = &mut self.keep_draft_in_secs {
            *secs -= dt_sec;
            if *secs <= 0.0 {
                self.keep_draft(host);
            }
        }
    }

    fn draw_surface(&self, _app: &AppState, _surface: CommandSurface, out: &mut SurfaceCommands) {
        if let Some(effect) = &self.look.effect {
            effect.draw(Instant::now(), CLAUDE, out);
        }
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.is_reading() || !self.pasting.is_empty() || self.keep_draft_in_secs.is_some() || self.copy.is_due() || self.previews.is_due()
    }

    /// The chat's pane closes: the words in the box wait in their file.
    fn left(&mut self, host: &mut Host<AppState>) {
        self.keep_draft(host);
    }

    /// The window closes: the last moment to keep the words in the box.
    fn quitting(&mut self, host: &mut Host<AppState>) {
        self.keep_draft(host);
    }

    /// Needed beside `quitting`: a Storvald that is ended by force while
    /// another window has the keyboard gets no other call.
    ///
    /// Whoever comes back to the window presses Esc twice again.
    fn focus_lost(&mut self, host: &mut Host<AppState>) {
        self.keep_draft(host);
        self.ask_to_stop(host, false);
    }

    /// Ctrl+F finds words in what was said, F3 goes to the next place of them: a
    /// sheet over that closes. Ctrl+F in the bar goes on in all files of the
    /// project. Any key after the first Esc takes away what that one asked,
    /// and does what it does otherwise.
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        self.ask_to_stop(host, false);
        if go_on_in_all_files(host, &self.find, NAMES.talk, key, mods) {
            return true;
        }
        let is_for_find: bool = self.find.shortcut(host, NAMES.talk, key, mods);
        if is_for_find {
            self.sheet.hide(host);
            offer_all_files(host, &self.find, NAMES.talk);
        }
        is_for_find
    }

    fn picture_pasted(&mut self, host: &mut Host<AppState>, picture: Picture) {
        self.add_picture(host, || Ok(picture));
    }

    /// Picture files dropped on the chat, or copied in Explorer and pasted.
    fn files_given(&mut self, host: &mut Host<AppState>, files: &[PathBuf]) -> bool {
        for file in files {
            let file: PathBuf = file.clone();
            self.add_picture(host, move || chat_pictures::read(&file));
        }
        host.focus(NAMES.prompt);
        true
    }

    /// Back (Esc) closes a picture shown large, goes from a step to all of its
    /// group and from there to the talk, closes the find bar, or asks whether to
    /// stop Claude (`ask_to_stop`). Pressed again, it stops Claude.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.is_large_shown {
            self.close_large(host);
            return Back::Stay;
        }
        if self.sheet.back(host, &self.folder, &self.look.background) {
            return Back::Stay;
        }
        if self.find.close(host, NAMES.talk) {
            host.focus(NAMES.prompt);
            return Back::Stay;
        }
        match &self.chat {
            Some(_) if matches!(self.look.doing, Doing::Stopping { .. }) => Back::Stay,
            Some(chat) if self.look.is_working => {
                let chat: Arc<Chat> = chat.clone();
                let is_asked: bool = self.is_stop_asked;
                self.ask_to_stop(host, !is_asked);
                if is_asked {
                    chat.stop();
                }
                Back::Stay
            }
            _ => Back::Leave,
        }
    }

    /// Gives what was said the room of the chat's text area, and moves the line
    /// that says what Claude does with the text, out of view as the person
    /// scrolls back.
    ///
    /// Needed for the first because the Document is as tall as its words
    /// (`height=hug`), and such a Document takes its most height as a number;
    /// for the second because the line is a box of its own over the Document's
    /// foot, which the Document does not scroll.
    fn after_layout(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_keyboard_due) {
            host.focus(NAMES.prompt);
        }
        self.find.after_layout(host, NAMES.talk);
        offer_all_files(host, &self.find, NAMES.talk);
        if self.previews.after_layout(host) {
            self.end.let_go();
        }
        // `layout.rect` is in sizes on screen, a size written on a box in
        // sizes as the file writes them: the chat's zoom is between them.
        let zoom: f32 = host.ui.runtime.resolved().zoom_of(NAMES.talk);
        let room: Epx = layout.rect(NAMES.talk_area).h / zoom;
        if room != self.talk_room {
            self.talk_room = room;
            host.ui.runtime.set_prop(NAMES.talk, prop::MAX_HEIGHT, room);
        }
        self.sheet.fit(host, layout, zoom);
        // No further than out of view: a scroll far up writes nothing here.
        let scrolled_back: Epx = (host.ui.scroll_range(NAMES.talk).y - host.ui.scroll_of(NAMES.talk).y).max(Epx::ZERO);
        let moved_down: Epx = scrolled_back.min(layout.rect(NAMES.doing_line).h) / zoom;
        if moved_down != self.line_moved_down {
            self.line_moved_down = moved_down;
            host.ui.runtime.set_prop(NAMES.doing_line, prop::TRANSLATE_Y, moved_down);
        }
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::PromptKey => {
                if matches!(event.kind, EventKind::Key { key: Key::Enter, .. }) {
                    self.send(host);
                }
            }
            // The box's `change`: Enter sent its words already, and leaving it
            // sends nothing.
            Handler::Prompt => {}
            Handler::PromptTyped => {
                self.keep_open(host);
                self.keep_draft_in_secs.get_or_insert(KEEP_DRAFT_AFTER_SECS);
            }
            // The box to write in has the keyboard once a list is closed.
            Handler::ModelPressed => {
                if let Some(chat) = self.chat.clone() {
                    host.focus(NAMES.prompt);
                    self.show_models(host, &chat);
                }
            }
            Handler::ModelPicked(ItemKey::Str(id)) => self.pick(host, &Pick::Model(id)),
            Handler::EffortPicked(ItemKey::Str(effort)) => self.pick(host, &Pick::Effort(effort)),
            // Their keys are words.
            Handler::ModelPicked(_) | Handler::EffortPicked(_) => {}
            Handler::ContextPressed => {
                host.focus(NAMES.prompt);
                host.ui.open_menu(NAMES.context);
            }
            Handler::CompactPressed => {
                self.keep_open(host);
                if let Some(chat) = self.chat.clone().filter(|chat| self.start(host, chat)) {
                    chat.compact();
                    host.ui.set_scroll(NAMES.talk, PAST_THE_END);
                    self.follow(host);
                }
                host.focus(NAMES.prompt);
            }
            Handler::AgentsToggled(is_on) => {
                if is_on {
                    self.sheet.open_tasks(host, &self.look.background, NAMES.agents);
                } else {
                    self.sheet.close(host);
                }
                host.focus(NAMES.prompt);
            }
            Handler::TasksLinePressed => {
                self.sheet.open_tasks(host, &self.look.background, NAMES.tasks_line);
                host.focus(NAMES.prompt);
            }
            Handler::StepPressed(key) => {
                let ItemKey::Str(key) = key else { return };
                let file: Option<String> = key.parse().ok().and_then(|at| self.sheet.press(host, &self.folder, &self.look.background, at));
                if let Some(address) = file {
                    self.open_file(host, &address);
                }
            }
            Handler::TaskPressed(key) => {
                if let Some(task) = steps_sheet::task_of_row(&self.look.background, &key) {
                    self.sheet.press_task(host, task);
                }
            }
            Handler::SheetBack => drop(self.sheet.back(host, &self.folder, &self.look.background)),
            Handler::SheetClosed => self.sheet.close(host),
            Handler::StepLinkPressed(link) => {
                let Some(address) = host.ui.link_url(NAMES.step_text, link).map(str::to_string) else { return };
                if address != ALL_IT_WROTE {
                    self.open_file(host, &address);
                } else if let Some((chat, task)) = self.chat.as_ref().zip(self.sheet.open_task())
                    && let Some(kept) = task.keep_all(chat.folder(), &self.session)
                {
                    self.open_file(host, &kept);
                }
            }
            Handler::StopTask(key) => {
                if let Some((chat, task)) = self.chat.as_ref().zip(steps_sheet::task_of_row(&self.look.background, &key)) {
                    chat.stop_task(&task.id);
                }
                host.focus(NAMES.prompt);
            }
            Handler::EndPressed => {
                host.ui.set_scroll(NAMES.talk, PAST_THE_END);
                host.focus(NAMES.prompt);
            }
            // Said meanwhile: it stays where it is, in the talk.
            Handler::EditQueued(row) => {
                if let (Some(chat), Some(message)) = (self.chat.clone(), self.look.queued.get(row).cloned())
                    && chat.take_queued(row, &message)
                {
                    self.put_in_box(host, &message);
                }
                host.focus(NAMES.prompt);
            }
            Handler::QueuedPicturePressed(_, link) => {
                let address: Option<String> = host.ui.link_url(event.node, link).map(str::to_string);
                if let Some(path) = address.as_deref().and_then(chat_pictures::shown_large) {
                    self.show_large(host, path);
                }
            }
            Handler::RemoveQueued(row) => {
                if let (Some(chat), Some(message)) = (&self.chat, self.look.queued.get(row)) {
                    chat.remove_queued(row, message);
                }
                host.focus(NAMES.prompt);
            }
            Handler::RemoteChanged(is_on) => {
                let Some(chat) = self.chat.clone() else { return };
                // A chat at rest starts its program first: that is what the
                // person reaches from elsewhere.
                if !is_on || self.start(host, &chat) {
                    chat.set_remote_control(is_on);
                } else {
                    host.ui.set_checked(NAMES.remote_control.root, false);
                }
            }
            Handler::RemoteOpened => {
                if let RemoteControl::On(page) | RemoteControl::Reconnecting(page) = &self.look.remote_control
                    && turbodot::is_web_or_mail(page)
                {
                    host.platform.open_url(page);
                }
            }
            Handler::ChatZoomed => host.app.take_zoom(zoom_parts::AI_SESSIONS, event.kind),
            Handler::SendPressed => {
                self.send(host);
                host.focus(NAMES.prompt);
            }
            Handler::StopPressed => {
                if let Some(chat) = &self.chat {
                    chat.stop();
                }
                host.focus(NAMES.prompt);
            }
            Handler::AllowPressed => self.answer(host, &Answer::Allow),
            Handler::DenyPressed => self.answer(host, &Answer::Deny),
            // A question's own row has no choice in its key.
            Handler::ChoicePressed(key) => {
                let ItemKey::Str(key) = key else { return };
                let Some((of, at)) = key.split_once('/').and_then(|(of, at)| Some((of.parse().ok()?, at.parse().ok()?))) else { return };
                self.choices.press(of, at);
                if self.choices.is_one_press() {
                    self.answer(host, &Answer::Words(self.choices.words(None)));
                } else {
                    self.show_choices(host);
                }
            }
            Handler::AnswerPressed => {
                let words: Vec<Option<String>> = self.choices.words(None);
                // With nothing picked there is nothing to answer: "Skip" says
                // that.
                if words.iter().any(Option::is_some) {
                    self.answer(host, &Answer::Words(words));
                }
            }
            Handler::PassedOver => self.answer(host, &Answer::Words(vec![None; self.choices.asked.len()])),
            Handler::LargeClosed => self.close_large(host),
            Handler::PastedLinkPressed(link) => {
                let Some(address) = host.ui.link_url(NAMES.pasted, link).map(str::to_string) else { return };
                if let Some(path) = chat_pictures::shown_large(&address) {
                    self.show_large(host, path);
                } else if let Some(at) = address.strip_prefix("remove:").and_then(|at| at.parse().ok()) {
                    self.pasted.remove(at);
                    self.show_pasted(host);
                    host.focus(NAMES.prompt);
                }
            }
            Handler::Find => {
                match self.find.handle(host, NAMES.talk, &event) {
                    FindBarEvent::Closed => host.focus(NAMES.prompt),
                    FindBarEvent::MorePressed => _ = find_in_all_files(host, self.find.words()),
                    FindBarEvent::Typed | FindBarEvent::Moved => {}
                }
            }
            Handler::CopyCode(code) => self.copy.pressed(host, event.node, &code.text),
            Handler::PreviewCode(code) => {
                self.previews.pressed(host, event.node, NAMES.talk_gogo_code.at(code.row).preview, &code);
                host.focus(NAMES.prompt);
            }
            // Claude writes on in it.
            Handler::GogoCodeChanged(code) => {
                let boxes = NAMES.talk_gogo_code.at(code.row);
                self.previews.code_changed(host, boxes.preview_code, boxes.preview, &code);
            }
            Handler::RunCode(code) => {
                let (of, chat): (&Path, String) = (&self.folder, chat_path(&self.session));
                host.with_parent_page(|project: &mut ProjectPage, host| project.run_code_beside_pane_of(host, of, &chat, &code));
            }
            // A picture shows large, and a group of steps in the sheet.
            Handler::LinkPressed(link) => {
                let Some(address) = host.ui.link_url(NAMES.talk, link).map(str::to_string) else { return };
                if let (Some(group), Some(chat)) = (group_at(&address), self.chat.clone()) {
                    if let Some(file) = self.sheet.open_steps(host, &chat, &self.folder, &self.look.background, group) {
                        self.open_file(host, &file);
                    }
                } else if let Some(path) = chat_pictures::shown_large(&address) {
                    self.show_large(host, path);
                } else {
                    self.open_file(host, &address);
                }
            }
        }
    }
}

/// The words of `message` in one line.
fn words_in_a_line(message: &Message) -> String {
    message.words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `message` in one line for a screen reader: its words, then how many pictures
/// go with them.
fn in_a_line(message: &Message) -> String {
    let words: String = words_in_a_line(message);
    let pictures: String = match message.pictures.len() {
        0 => return words,
        1 => "1 picture".to_string(),
        count => format!("{count} pictures"),
    };
    if words.is_empty() { pictures } else { format!("{words} ({pictures})") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Choice;

    #[test]
    fn a_message_is_said_in_a_line() {
        let line = |words: &str, pictures: usize| in_a_line(&Message { words: words.to_string(), pictures: vec!["a.png".to_string(); pictures] });
        assert_eq!([line("Make it\n\n  fire", 0), line("", 1), line("Like these", 2)], ["Make it fire", "1 picture", "Like these (2 pictures)"]);
    }

    /// Words the person wrote answer what has nothing picked. With something
    /// picked for each question they are told after the last, so none is lost.
    #[test]
    fn own_words_answer_what_is_not_picked() {
        let asked = |question: &str| Asked { question: question.to_string(), choices: ["Red", "Blue"].map(|label| Choice { label: label.to_string(), about: String::new() }).to_vec(), takes_many: false };
        let mut choices: Choices = Choices::new(vec![asked("Sky?"), asked("Sea?")]);
        let some = |words: &str| Some(words.to_string());
        assert_eq!(choices.words(Some("Green")), [some("Green"), some("Green")]);
        choices.press(0, 0);
        assert_eq!(choices.words(Some("Green")), [some("Red"), some("Green")]);
        assert_eq!(choices.words(None), [some("Red"), None]);
        choices.press(1, 1);
        assert_eq!(choices.words(Some("but darker")), [some("Red"), some("Blue. but darker")]);
        // A place no choice has picks nothing.
        choices.press(1, 2);
        choices.press(2, 0);
        assert_eq!(choices.words(None), [some("Red"), None]);
    }
}
