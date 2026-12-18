//! The page of one chat with Claude Code, in its pane of a project's page:
//! what was said, what Claude asks, and the box the person writes in.
//! Picture: `ui/chat_page.gogo`.
//!
//! The chat itself (`chat`) goes on without it; the page shows what is new at
//! each of its frames. A chat opens at its end, its file read on a thread. No
//! `claude` starts because a chat shows: a new session's starts with the
//! session, an old one's with the first message (docs/todo-claude.md/CL29).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use turbodot::gogo::{Key, PointEpx};
use turbodot::prelude::*;

use crate::AppState;
use crate::agent::Question;
use crate::chat::{Chat, Look};
use crate::chat_text::what_it_would_do;
use crate::file_page::linked_file;
use crate::project_page::ProjectPage;
use crate::ui::chat_page::{Handler, NAMES, PAGE};

/// How long a page that is made waits for its chat: a short one is read in a
/// millisecond, and the pane opens with its words in it.
const WAIT_FOR_CHAT: Duration = Duration::from_millis(10);

/// Further down than any chat goes: gogo brings it back to its end.
const PAST_THE_END: PointEpx = PointEpx { x: Epx::ZERO, y: Epx(1.0e9) };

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
    reading: Option<Receiver<ReadChat>>,
    /// How much of the chat's Markdown the Document has.
    shown: usize,
    /// What the page shows beside it.
    look: Look,
    /// The talk's end shows, and stays in view as it grows: the person did
    /// not scroll back in it.
    is_at_end: bool,
    /// How far the talk was scrolled, and could be, at the frame before.
    scrolled: Epx,
    range: Epx,
    /// The box to write in takes the keyboard after the next layout.
    is_keyboard_due: bool,
}

impl ChatPage {
    /// The page of the chat of the session in the folder `session` of the
    /// project in `folder`. `is_keyboard_due`: the person opened it, and
    /// writes next.
    pub fn new(folder: PathBuf, session: String, is_keyboard_due: bool) -> ChatPage {
        ChatPage { folder, session, chat: None, reading: None, shown: 0, look: Look::default(), is_at_end: true, scrolled: Epx::ZERO, range: Epx::ZERO, is_keyboard_due }
    }

    /// Takes the keyboard: the chat's pane was picked. What of the page has
    /// it keeps it, else the box to write in takes it.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        let node: NodeId = host.ui.input.focused().unwrap_or(NAMES.prompt);
        host.focus(node);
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
        let mut look: Look = chat.look(self.shown);
        let more: String = std::mem::take(&mut look.more);
        if !more.is_empty() {
            self.shown += more.len();
            host.ui.append_markdown(NAMES.talk, &more);
        }
        host.ui.set_visible(NAMES.nothing_said, self.shown == 0);
        self.stay_at_end(host, !more.is_empty() || look != self.look);
        if look == self.look {
            return;
        }
        // Its program ended with something left to say to it: another says it.
        if !look.waiting.is_empty() && !chat.is_running() {
            self.start(host, &chat);
        }
        ChatPage::say(host, NAMES.doing, &look.doing);
        let waits: String = match look.waiting.as_slice() {
            [] => String::new(),
            [one] => format!("Goes when Claude is done: {}", one.lines().next().unwrap_or_default()),
            more => format!("{} messages go when Claude is done.", more.len()),
        };
        ChatPage::say(host, NAMES.waits, &waits);
        host.ui.set_visible(NAMES.stop, look.is_working);
        if look.question != self.look.question {
            self.show_question(host, look.question.as_ref());
        }
        let more: String = if look.more_questions > 0 { format!("and {} more", look.more_questions) } else { String::new() };
        host.ui.set_text(NAMES.more_questions, &more);
        self.look = look;
    }

    /// Keeps the talk's end in view, unless the person scrolled back in it.
    /// `has_news`: the talk grows in this frame, or what is under it does.
    ///
    /// Needed beside gogo's own rule, which keeps a Document at its end once
    /// it was scrolled there: one whose text fits keeps its start in view, at
    /// the first line too many and when a question takes of its room.
    fn stay_at_end(&mut self, host: &mut Host<AppState>, has_news: bool) {
        /// Less than this from the end is at the end.
        const SLACK: Epx = Epx(2.0);
        let (scrolled, range): (Epx, Epx) = (host.ui.scroll_of(NAMES.talk).y, host.ui.scroll_range(NAMES.talk).y);
        let is_at_end: bool = scrolled >= range - SLACK;
        // A shorter range moves a talk at its end back too: that was not the
        // person.
        let has_gone_back: bool = scrolled < self.scrolled - SLACK && range >= self.range - SLACK;
        self.is_at_end = is_at_end || (self.is_at_end && !has_gone_back);
        (self.scrolled, self.range) = (scrolled, range);
        if self.is_at_end && (!is_at_end || (has_news && range == Epx::ZERO)) {
            host.ui.set_scroll(NAMES.talk, PAST_THE_END);
        }
    }

    /// Writes `words` on the Label `label`, which takes no room with none.
    fn say(host: &mut Host<AppState>, label: NodeId, words: &str) {
        host.ui.set_text(label, words);
        host.ui.set_visible(label, !words.is_empty());
    }

    /// Shows what Claude asks, or takes it away.
    fn show_question(&self, host: &mut Host<AppState>, question: Option<&Question>) {
        host.ui.set_visible(NAMES.question, question.is_some());
        let Some(question) = question else { return };
        let about: String = if question.about.trim().is_empty() { String::new() } else { format!(": {}", question.about.trim()) };
        host.ui.set_text(NAMES.question_title, &format!("Claude asks to use {}{about}", question.call.name));
        host.ui.set_markdown(NAMES.question_detail, &what_it_would_do(&question.call, &self.folder));
        host.ui.set_scroll(NAMES.question_detail, PointEpx::ZERO);
    }

    /// Answers what Claude asks. The box to write in has the keyboard after
    /// it: the person says more there, or nothing.
    fn answer(&self, host: &mut Host<AppState>, is_allowed: bool) {
        if let (Some(chat), Some(question)) = (&self.chat, &self.look.question) {
            chat.answer(&question.id, is_allowed);
        }
        host.focus(NAMES.prompt);
    }

    /// Starts the chat's program when it does not run, and says why when that
    /// cannot be. Returns whether it runs.
    fn start(&self, host: &mut Host<AppState>, chat: &Arc<Chat>) -> bool {
        let started: Result<(), String> = host.app.start_chat(chat);
        ChatPage::say(host, NAMES.problem, started.as_ref().err().map(String::as_str).unwrap_or_default());
        started.is_ok()
    }

    /// Says what is in the box, and empties it. A chat whose program does not
    /// run starts it first; when that cannot be, the words stay.
    fn send(&mut self, host: &mut Host<AppState>) {
        let words: String = host.ui.text_of(NAMES.prompt).unwrap_or_default().trim().to_string();
        let Some(chat) = self.chat.clone().filter(|_| !words.is_empty()) else { return };
        if self.start(host, &chat) {
            chat.say(&words);
            host.ui.set_text(NAMES.prompt, "");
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
        self.chat = Some(chat);
        self.take_read(host, WAIT_FOR_CHAT);
        self.follow(host);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.take_read(host, Duration::ZERO);
        self.follow(host);
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.is_reading()
    }

    /// Back (Esc) stops Claude, as in its own terminal.
    fn back(&mut self, _host: &mut Host<AppState>) -> Back {
        match &self.chat {
            Some(chat) if self.look.is_working => {
                chat.stop();
                Back::Stay
            }
            _ => Back::Leave,
        }
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_keyboard_due) {
            host.focus(NAMES.prompt);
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
            Handler::AllowPressed => self.answer(host, true),
            Handler::DenyPressed => self.answer(host, false),
            // A web page opens in the browser (TurboDot). A file opens in a
            // pane of its own, at the line the link names.
            Handler::LinkPressed(link) => {
                let Some(address) = host.ui.link_url(NAMES.talk, link).map(str::to_string) else { return };
                if turbodot::is_web_or_mail(&address) {
                    return;
                }
                let line: Option<u32> = address.rsplit_once("#L").and_then(|(_, line)| line.parse().ok());
                if let Some(path) = linked_file("", &address) {
                    host.with_parent_page(|project: &mut ProjectPage, host| match line {
                        Some(line) => project.open_at_line(host, path, line),
                        None => project.open_link(host, path),
                    });
                }
            }
        }
    }
}
