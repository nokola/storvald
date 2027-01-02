//! A chat with Claude Code in a pane of a project's page, run with no window
//! and no `claude`: a recorded one answers (`place`, `streams/`), or the test
//! says what it writes.

use crate::place;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use place::*;
use serde_json::{Value, json};
use storvald::chat::{Author, Chat, Piece, pieces_in};
use storvald::chat_page::{ChatPage, DRAFT_FILE_NAME};
use storvald::chat_text::ToolOutcome;
use storvald::claude_anims::{AT_WORK, COMPACTING, ClaudeAnim, LATE_AT_NIGHT};
use storvald::claude_code::ProgramStart;
use storvald::pane_kind::guest_path;
use storvald::programs::{FromProgram, OsPrograms, Programs, shell_in};
use storvald::project_page::ProjectPage;
use storvald::run_code::Shell;
use storvald::sessions::chat_path;
use storvald::terminal::terminal_path;
use storvald::side_rows::{List, RowKey};
use storvald::zoom_parts;
use storvald::ui::chat_page;
use storvald::{AppState, WINDOW_SIZE_EPX};
use turbodot::{PlatformAsk, Program};
use turbodot::updates::RunningProgram;
use turbodot::gogo::{Draw, ImageKey, Key, Kind, Mods, MouseCursor, NodeId, NodeName, Phase, PointEpx, PropKey, RectEpx, Value as PropValue, prop};
use turbodot::prelude::{Epx, ItemKey, PageUi};

/// Nodes of a chat's page.
const CHAT: chat_page::Names = chat_page::NAMES;

const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };

/// The box for the page in the pane of the chat of the session in the folder
/// `session`.
fn pane_of(program: &Program<AppState>, session: &str) -> Option<NodeId> {
    let ui: &PageUi = content(program);
    Some(PROJECT.open_files.at(ui.row_for_key(PROJECT.panes, &ItemKey::from(chat_path(session).as_str()))?).content)
}

/// The chat's page of the session in the folder `session`.
fn chat_ui<'a>(program: &'a Program<AppState>, session: &str) -> &'a PageUi {
    program.child_page_ui_in(&[shown_box(program), pane_of(program, session).expect("the chat has a pane")]).expect("its page")
}

/// All that a chat's page shows of what was said, as Markdown, but for how long
/// each tool ran (`times`): a test on a slow machine waits a second or more.
fn talk(program: &Program<AppState>, session: &str) -> String {
    let whole: &str = chat_ui(program, session).source_of(CHAT.talk).unwrap_or_default();
    let mut parts = whole.split(TIME_START);
    let first: &str = parts.next().unwrap_or_default();
    first.to_string() + &parts.map(|part| part.split_once("</span>").expect("a time ends").1).collect::<String>()
}

/// What a time in a tool's line starts with.
const TIME_START: &str = " <span style='color:#9AA3AD'>";

/// How long each tool ran that says a time, from the first on: `1s`.
fn times(program: &Program<AppState>, session: &str) -> Vec<String> {
    let whole: &str = chat_ui(program, session).source_of(CHAT.talk).unwrap_or_default();
    whole.split(TIME_START).skip(1).map(|part| part.split_once("</span>").expect("a time ends").0.to_string()).collect()
}

fn label(program: &Program<AppState>, session: &str, node: NodeId) -> String {
    let ui: &PageUi = chat_ui(program, session);
    if ui.layout().expect("laid out").rect(node).h > Epx::ZERO { ui.text_of(node).unwrap_or_default().to_string() } else { String::new() }
}

/// The animation that the chat's page shows beside what Claude does. `None`
/// while its picture takes no room.
fn shown_anim(program: &Program<AppState>, session: &str) -> Option<&'static ClaudeAnim> {
    let ui: &PageUi = chat_ui(program, session);
    if ui.layout().expect("laid out").rect(CHAT.claude_anim).h <= Epx::ZERO {
        return None;
    }
    let picture: ImageKey = ui.kept.look().get(&ui.page, CHAT.claude_anim, prop::SOURCE)?;
    AT_WORK.iter().chain(LATE_AT_NIGHT).chain(COMPACTING).find(|anim| anim.picture == picture)
}

fn is_one_of(anims: &[ClaudeAnim], anim: &ClaudeAnim) -> bool {
    anims.contains(anim)
}

/// Whether the line under the chat says that Claude thinks: one of the
/// animations for work shows, with its words beside it, and "Thinking".
fn says_claude_thinks(program: &Program<AppState>, session: &str) -> bool {
    says_claude_does(program, session, "Thinking")
}

fn says_claude_does(program: &Program<AppState>, session: &str, step: &str) -> bool {
    label(program, session, CHAT.doing_step) == step && shown_anim(program, session).is_some_and(|anim| (is_one_of(AT_WORK, anim) || is_one_of(LATE_AT_NIGHT, anim)) && label(program, session, CHAT.doing_beside_anim) == anim.caption)
}

/// What moves on the chat's tab in the place of Claude's icon: "busy", "asks".
/// "": the icon shows.
///
/// Red here when two of the three show, or the one that shows stands still.
#[track_caller]
fn sign_on_tab(program: &Program<AppState>, session: &str) -> &'static str {
    let ui: &PageUi = content(program);
    // Its own path is in a guest's.
    let path: String = chat_path(session);
    let is_its = |key: &ItemKey| matches!(key, ItemKey::Str(key) if key.contains(&path));
    let pane: NodeId = ui.rows(PROJECT.open_files).into_iter().find(|row| ui.row_key(*row).is_some_and(is_its)).expect("the chat has a pane");
    let strip: NodeId = ui.strip_of_pane(pane).expect("its strip");
    let row: NodeId = ui.runtime.picked_tab_row(&ui.page, strip).expect("its tab, the picked one");
    let shown: Vec<(NodeId, &str)> = ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Image && ui.layout().expect("laid out").rect(*node).w > Epx::ZERO).map(|node| (node, ui.page.str(ui.page.nodes[node.index()].name).rsplit('/').next().unwrap_or_default())).filter(|(_, name)| ["icon", "busy", "asks"].contains(name)).collect();
    let &[(node, shown)] = &shown[..] else { panic!("one of the three: {shown:?}") };
    assert_eq!(ui.runtime.is_picture_moving(node), shown != "icon", "{shown} moves");
    match shown {
        "busy" => "busy",
        "asks" => "asks",
        _ => "",
    }
}

/// What the line under the chat says that Claude does: beside the animation,
/// or a program that starts, in words alone. "" while a tool runs: the tool's
/// line in the chat says what it is.
fn doing_words(program: &Program<AppState>, session: &str) -> String {
    let (beside_anim, alone): (String, String) = (label(program, session, CHAT.doing_beside_anim), label(program, session, CHAT.doing));
    assert!(beside_anim.is_empty() || alone.is_empty(), "one line: {beside_anim:?} {alone:?}");
    beside_anim + &alone
}

/// How long the line under the chat says that what Claude does has taken;
/// "" while it says no time.
fn doing_time(program: &Program<AppState>, session: &str) -> String {
    label(program, session, CHAT.doing_beside_anim_time)
}

/// Where `node` of the chat's page is in the window.
fn place_of(program: &Program<AppState>, session: &str, node: impl NodeName) -> RectEpx {
    chat_ui(program, session).layout().expect("laid out").rect(node)
}

/// Where a node of the chat's page shows, moved as its `translate.y=` says.
fn shown_place_of(program: &Program<AppState>, session: &str, node: NodeId) -> RectEpx {
    let ui = chat_ui(program, session);
    let mut place: RectEpx = place_of(program, session, node);
    place.y += ui.runtime.resolved().get(&ui.page, node, prop::TRANSLATE_Y).unwrap_or(Epx::ZERO);
    place
}

/// Each task in the list that "Agents" opens: what it does, more about it, and
/// its "Stop" when that shows.
fn tasks_shown(program: &Program<AppState>, session: &str) -> Vec<(String, String, Option<NodeId>)> {
    rows_shown(program, session, CHAT.tasks)
}

/// The rows of the messages that are queued.
fn queued_rows(program: &Program<AppState>, session: &str) -> Vec<chat_page::QueuedSlot> {
    chat_ui(program, session).rows(CHAT.queued).into_iter().map(|row| CHAT.queued.at(row)).collect()
}

/// The messages that are queued, each with its "Remove".
fn queued(program: &Program<AppState>, session: &str) -> Vec<(String, NodeId)> {
    let words = |row: &chat_page::QueuedSlot| chat_ui(program, session).text_of(row.queued_words).unwrap_or_default().to_string();
    queued_rows(program, session).iter().map(|row| (words(row), row.remove_queued)).collect()
}

fn queued_words(program: &Program<AppState>, session: &str) -> Vec<String> {
    queued(program, session).into_iter().map(|(words, _)| words).collect()
}

/// The rows of `list`: two texts each, and its button when that shows.
fn rows_shown(program: &Program<AppState>, session: &str, list: impl turbodot::gogo::RepeatName) -> Vec<(String, String, Option<NodeId>)> {
    fn boxes_in(ui: &PageUi, node: NodeId, out: &mut Vec<NodeId>) {
        out.push(node);
        for child in ui.page.children(node).collect::<Vec<NodeId>>() {
            boxes_in(ui, child, out);
        }
    }
    let ui: &PageUi = chat_ui(program, session);
    let shown = |row: &NodeId| {
        let mut boxes: Vec<NodeId> = Vec::new();
        boxes_in(ui, *row, &mut boxes);
        let of_kind = |kind: Kind| boxes.iter().copied().filter(move |node| ui.page.nodes[*node].kind == kind);
        let words: Vec<String> = of_kind(Kind::Label).map(|label| ui.text_of(label).unwrap_or_default().to_string()).collect();
        (words[0].clone(), words[1].clone(), of_kind(Kind::Button).find(|button| ui.layout().expect("laid out").rect(*button).h > Epx::ZERO))
    };
    ui.runtime.items(&ui.page, list).iter().map(shown).collect()
}

fn is_there(program: &Program<AppState>, session: &str, node: impl NodeName) -> bool {
    place_of(program, session, node).h > Epx::ZERO
}

fn press(program: &mut Program<AppState>, session: &str, node: impl NodeName) {
    let rect: RectEpx = place_of(program, session, node);
    assert!(rect.h > Epx::ZERO, "it shows");
    tap_at(program, rect.center());
}

/// Presses the last link of what was said, over the line that says what Claude
/// does: where the mouse is a hand.
fn press_last_link(program: &mut Program<AppState>, session: &str) {
    let line: RectEpx = place_of(program, session, CHAT.doing_line);
    let places = (1..60).flat_map(|up| (4..100).map(move |right| PointEpx { x: line.x + Epx(right as f32 * 6.0), y: line.y - Epx(up as f32 * 4.0) }));
    for at in places {
        program.hover(at);
        if program.mouse_cursor() == MouseCursor::Hand {
            tap_at(program, at);
            return;
        }
    }
    panic!("no link over the line: {}", talk(program, session));
}

/// Types `words` and presses Enter, the chat's box having the keyboard.
fn say(program: &mut Program<AppState>, words: &str) {
    for letter in words.chars() {
        program.key(if letter == '\n' { Key::Enter } else { Key::Char(letter) }, if letter == '\n' { SHIFT } else { Mods::NONE });
    }
    program.key(Key::Enter, Mods::NONE);
    frame(program);
    frame(program);
}

/// What the tabs over the panes of the files and chats say: right of the side
/// pane, whose rows have titles too.
fn tab_titles(program: &Program<AppState>) -> Vec<String> {
    let ui: &PageUi = content(program);
    let side: RectEpx = rect(program, PROJECT.side_pane);
    (0..ui.page.nodes.len())
        .map(NodeId::from_index)
        .filter(|node| ui.page.nodes[node.index()].kind == Kind::Label && ui.page.str(ui.page.nodes[node.index()].name).ends_with("/title"))
        .filter(|node| rect(program, *node).w > Epx::ZERO && rect(program, *node).x > side.x + side.w)
        .filter_map(|node| ui.text_of(node).map(str::to_string))
        .collect()
}

/// A project with a new chat in it, opened by "+ New session", whose program
/// may still start. Returns its session's folder too.
fn with_chat_that_starts(place: &Place) -> (Program<AppState>, String) {
    let mut program: Program<AppState> = place.start_and_look();
    start_session_by(&mut program, &RowKey::NewSession);
    let [session] = place.sessions().try_into().expect("one session's folder");
    // Its page says so once it has read the chat's file, on a thread: a few
    // frames later on a busy machine.
    until(&mut program, |program| program.app().chats.iter().all(|chat| chat.is_running()) && is_there(program, &session, CHAT.nothing_said));
    (program, session)
}

/// As `with_chat_that_starts`, once the program runs.
fn with_chat(place: &Place) -> (Program<AppState>, String) {
    let with_chat: (Program<AppState>, String) = with_chat_that_starts(place);
    place.programs.chat(0);
    with_chat
}

/// The words in the box to write in.
fn typed(program: &Program<AppState>, session: &str) -> String {
    chat_ui(program, session).text_of(CHAT.prompt).unwrap_or_default().to_string()
}

/// The page of a new chat takes words while its program still starts, which
/// can take seconds. They are said once it runs, also when the chat's tab was
/// closed before; another model that was picked meanwhile is asked of it too.
///
/// Red when "+ New session" or Enter waits for the program, or the words are
/// lost.
#[test]
fn a_chat_takes_words_while_its_program_starts() {
    let place: Place = Place::new("chat_slow_start", &["main.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 0, room: 600_000 });
    let start = place.programs.starts.lock().unwrap();
    let (mut program, session) = with_chat_that_starts(&place);
    assert!(place.programs.chats.lock().unwrap().is_empty() && doing_words(&program, &session).is_empty());
    say(&mut program, "First");
    say(&mut program, "Second");
    assert_eq!((queued_words(&program, &session), typed(&program, &session)), (vec!["First".to_string(), "Second".to_string()], String::new()));
    assert_eq!(doing_words(&program, &session), "Claude Code is starting…");
    until(&mut program, |program| working_on(program) == ["  New session [busy]"]);
    drop(start);
    let claude: ChatProgram = place.programs.chat(0);
    until(&mut program, |_| claude.messages() == ["First\n\nSecond"]);
    until(&mut program, |program| says_claude_thinks(program, &session));
    assert!(queued(&program, &session).is_empty());
    assert_eq!(talk(&program, &session), "> First  \n>   \n> Second");
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut program, |program| is_at_rest(program) && label(program, &session, CHAT.model.node()) == "Opus 5.6");
    claude.end("");
    until(&mut program, |program| !program.app().chats[0].is_running());

    let start = place.programs.starts.lock().unwrap();
    say(&mut program, "Third");
    press(&mut program, &session, CHAT.model);
    frame(&mut program);
    pick_model(&mut program, &session, "Haiku 5.5");
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program);
    frame(&mut program);
    assert!(page(&program).open_files().is_empty(), "its tab is closed");
    drop(start);
    let claude: ChatProgram = place.programs.chat(1);
    until(&mut program, |_| claude.messages() == ["Third"]);
    assert_eq!(*claude.picks.lock().unwrap(), [json!({ "subtype": "set_model", "model": "haiku" })]);
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut program, |_| claude.is_let_go.load(std::sync::atomic::Ordering::Relaxed));
}

/// Words said to a program that then does not start come back into the box,
/// before what was typed meanwhile, and the chat says why. Enter tries again.
/// A chat closed before its program started starts none.
///
/// Red when the words are lost, or the chat tries again by itself without end.
#[test]
fn words_come_back_from_a_program_that_does_not_start() {
    let place: Place = Place::new("chat_no_start", &["main.rs"]);
    *place.programs.not_ready.lock().unwrap() = "Storvald's keeper of programs did not start".to_string();
    let start = place.programs.starts.lock().unwrap();
    let (mut program, session) = with_chat_that_starts(&place);
    program.paste_picture(picture(30, 20, [200, 20, 20]));
    until(&mut program, |program| is_there(program, &session, CHAT.pasted));
    say(&mut program, "Work");
    assert_eq!(queued(&program, &session).len(), 1);
    assert!(!is_there(&program, &session, CHAT.pasted));
    program.key(Key::Char('x'), Mods::NONE);
    drop(start);
    until(&mut program, |program| label(program, &session, CHAT.problem) == "Storvald's keeper of programs did not start");
    assert_eq!(typed(&program, &session), "Work\n\nx");
    assert!(is_there(&program, &session, CHAT.pasted) && queued(&program, &session).is_empty());
    assert!(!program.app().chats[0].is_running() && talk(&program, &session).is_empty());

    // The same again shows again.
    program.key(Key::Enter, Mods::NONE);
    until(&mut program, |program| typed(program, &session) == "Work\n\nx" && label(program, &session, CHAT.problem) == "Storvald's keeper of programs did not start");

    place.programs.not_ready.lock().unwrap().clear();
    program.key(Key::Enter, Mods::NONE);
    let claude: ChatProgram = place.programs.chat(0);
    until(&mut program, |_| claude.messages() == ["Work\n\nx"]);
    until(&mut program, |program| label(program, &session, CHAT.problem).is_empty() && typed(program, &session).is_empty());
    assert_eq!(kept_pictures(&place, &session).len(), 1);
    program.quitting();
    drop(program);

    let place: Place = Place::new("chat_closed_early", &["main.rs"]);
    let start = place.programs.starts.lock().unwrap();
    let (mut program, _) = with_chat_that_starts(&place);
    let chat = program.app().chats[0].clone();
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    until(&mut program, |_| !chat.is_running());
    drop(start);
    // Its thread has the chat no more: it is over.
    until(&mut program, |program| std::sync::Arc::strong_count(&chat) <= 1 + program.app().chats.iter().filter(|kept| std::sync::Arc::ptr_eq(kept, &chat)).count());
    assert!(place.programs.chats.lock().unwrap().is_empty());
}

/// The finished pieces in the chat's file.
fn pieces(place: &Place, session: &str) -> Vec<Piece> {
    pieces_in(&std::fs::read_to_string(place.folder.join(chat_path(session))).unwrap_or_default())
}

fn is_at_rest(program: &Program<AppState>) -> bool {
    program.app().chats.iter().all(|chat| chat.status() != Some("busy"))
}

/// The time `seconds` from now as Claude Code writes it, in UTC.
fn jiff_text(seconds: i64) -> String {
    jiff::Timestamp::from_second(jiff::Timestamp::now().as_second() + seconds).expect("a time").to_string()
}

/// What Claude Code writes for a turn that says `words`.
fn reply(words: &str) -> [Value; 2] {
    [json!({ "type": "assistant", "parent_tool_use_id": null, "message": { "content": [{ "type": "text", "text": words }] } }), json!({ "type": "result", "subtype": "success", "is_error": false })]
}

/// "+ New session" opens a chat in a pane of its own, its box ready to write
/// in, and has `claude` start at once, in lines and on a new conversation.
/// Pressed again before anything is said or typed there, it shows that one.
///
/// Red when a double press starts two, or a person with a message half
/// written gets no second session.
#[test]
fn a_new_session_is_a_chat() {
    let place: Place = Place::new("chat_new", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    assert_eq!(session.len(), "2026-12-18-2214".len(), "{session}");
    assert_eq!(page(&program).open_files(), [chat_path(&session)]);
    assert!(page(&program).temporary_files().is_empty(), "the next file does not take its place");
    let claude: ChatProgram = place.programs.chat(0);
    for (word, after) in [("--input-format", "stream-json"), ("--output-format", "stream-json"), ("--permission-mode", "auto"), ("--permission-prompt-tool", "stdio")] {
        assert_eq!(claude.arg_after(word).as_deref(), Some(after), "{word}");
    }
    assert!(claude.arg_after("--session-id").is_some() && claude.arg_after("--resume").is_none() && claude.arg_after("--name").is_none());
    assert!(claude.arg_after("--disallowedTools").is_none(), "it may ask questions with choices");
    assert!(claude.arg_after("--settings").is_some_and(|file| file.contains(&session)), "its own settings");
    assert!(place.programs.started.lock().unwrap().is_empty(), "no terminal");
    assert_eq!((working_on(&program), tab_titles(&program)), (vec!["  New session [idle]".to_string()], vec!["New session".to_string()]));
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    start_session_by(&mut program, &RowKey::NewSession);
    assert_eq!((place.sessions().len(), page(&program).open_files().len()), (1, 2), "nothing was said in it: no second one");
    let picked: Vec<ItemKey> = tree_ui(&program).selected_keys(TREE.lists);
    assert_eq!(picked.iter().filter_map(RowKey::of).collect::<Vec<_>>(), [session_key(&program, 0)], "its row is picked");
    assert!(is_there(&program, &session, CHAT.nothing_said) && !is_there(&program, &session, CHAT.stop) && !is_there(&program, &session, CHAT.question));

    say(&mut program, "Make the boss\nfire rings");
    assert_eq!(talk(&program, &session), "> Make the boss  \n> fire rings");
    assert_eq!(chat_ui(&program, &session).text_of(CHAT.prompt), Some(""), "the box is empty again");
    assert!(is_there(&program, &session, CHAT.stop) && !is_there(&program, &session, CHAT.nothing_said));
    assert!(says_claude_thinks(&program, &session), "{:?}", doing_words(&program, &session));
    // Enter sends, Shift+Enter starts a line. Claude hears it on a thread.
    until(&mut program, |_| claude.messages() == ["Make the boss\nfire rings"]);
    until(&mut program, |program| working_on(program) == ["  New session [busy]"]);
    say(&mut program, "   ");
    assert_eq!(claude.messages().len(), 1, "nothing to say");
    start_session_by(&mut program, &RowKey::NewSession);
    assert_eq!(place.sessions().len(), 2, "a second one");
    program.key(Key::Char('a'), Mods::NONE);
    start_session_by(&mut program, &RowKey::NewSession);
    assert_eq!(place.sessions().len(), 3, "a message is begun in the second");
}

/// A press in the side pane takes the keyboard from the chat's box, which
/// keeps what was typed until the person goes on there.
///
/// Red when letters typed after the press go into the message.
#[test]
fn a_press_in_the_side_pane_takes_the_keyboard() {
    let place: Place = Place::new("chat_keyboard", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    program.key(Key::Char('a'), Mods::NONE);
    tap(&mut program, &RowKey::List(List::Todos));
    program.key(Key::Char('b'), Mods::NONE);
    assert_eq!(chat_ui(&program, &session).text_of(CHAT.prompt), Some("a"));
    press(&mut program, &session, CHAT.prompt);
    program.key(Key::Char('c'), Mods::NONE);
    assert_eq!(chat_ui(&program, &session).text_of(CHAT.prompt), Some("ac"));
}

/// A whole talk, answered by a recorded Claude Code: its words as they come,
/// the questions with Allow and Deny, an edit's lines, a command, Stop, and a
/// message after it. What Storvald sends is what the real one understood.
///
/// Red when a later change of the reader loses a piece, shows one twice, or
/// answers a question in another form.
#[test]
fn a_recorded_talk_shows_and_is_kept() {
    let place: Place = Place::new("chat_recorded", &["main.rs"]);
    let record: Vec<(bool, Value)> = recorded(&place.folder);
    *place.programs.recorded.lock().unwrap() = record.clone();
    let (mut program, session) = with_chat(&place);
    let messages: Vec<String> = record.iter().filter(|(is_sent, line)| *is_sent && line["type"] == "user").map(|(_, line)| line["message"]["content"][0]["text"].as_str().expect("words").to_string()).collect();
    let [hello, write, edit, secret, echo, count, last] = messages.try_into().expect("seven messages");
    let asks = |program: &Program<AppState>| program.app().chats[0].status() == Some("asks");

    say(&mut program, &hello);
    until(&mut program, is_at_rest);
    assert!(talk(&program, &session).ends_with("\n\n## Hello\n\n**ready**"), "{}", talk(&program, &session));

    say(&mut program, &write);
    until(&mut program, asks);
    assert_eq!(label(&program, &session, CHAT.question_title), "Claude asks to use Write: notes.txt");
    assert_eq!(chat_ui(&program, &session).source_of(CHAT.question_detail), Some("[notes.txt](</notes.txt>)\n\n```diff\n+one\n+two\n+three\n```"));
    assert_eq!(working_on(&program), ["  New session [asks]"]);
    assert_eq!(doing_words(&program, &session), "", "Claude waits");
    press(&mut program, &session, CHAT.allow);
    until(&mut program, is_at_rest);
    assert!(!is_there(&program, &session, CHAT.question), "answered");
    assert!(talk(&program, &session).ends_with("\n\n- [tool_worked] Write [notes.txt](</notes.txt>)\n\n  ```diff\n  +one\n  +two\n  +three\n  ```\n\ndone"), "{}", talk(&program, &session));

    say(&mut program, &edit);
    until(&mut program, asks);
    press(&mut program, &session, CHAT.allow);
    until(&mut program, is_at_rest);
    let said: String = talk(&program, &session);
    assert!(said.contains("\n\n- [tool_worked] Read [notes.txt](</notes.txt>)\n- [tool_worked] Edit [notes.txt:2](</notes.txt#L2>)\n\n  ```diff\n  @@ -1,3 +1,3 @@\n   one\n  -two\n  +2\n   three\n  ```\n\ndone"), "{said}");

    say(&mut program, &secret);
    until(&mut program, asks);
    press(&mut program, &session, CHAT.deny);
    until(&mut program, is_at_rest);
    assert!(talk(&program, &session).ends_with("\n\n- [tool_failed] Write [secret.txt](</secret.txt>): you said no\n\nrefused"), "{}", talk(&program, &session));

    say(&mut program, &echo);
    until(&mut program, is_at_rest);
    assert!(talk(&program, &session).ends_with("\n\nThe command printed `hello`.") && talk(&program, &session).contains("\n\n- [tool_worked] Bash **Print hello to stdout**  \n  `echo hello` [show 1 line](</"), "{}", talk(&program, &session));

    say(&mut program, &count);
    until(&mut program, |program| says_claude_does(program, &session, "Writing"));
    assert!(program.back() && program.back(), "Esc twice stops Claude");
    until(&mut program, is_at_rest);
    let said: String = talk(&program, &session);
    assert!(said.contains("one\ntwo\nthree\n") && said.ends_with("\n\n*Stopped.*") && !said.contains("interrupted by user"), "{said}");

    say(&mut program, &last);
    until(&mut program, is_at_rest);
    assert!(talk(&program, &session).ends_with("\n\nninete"), "it goes on after a stop");

    // Word for word what the real one took, but for the number of the stop.
    let without_number = |mut line: Value| {
        if line["request"]["subtype"] == "interrupt" {
            line["request_id"] = Value::Null;
        }
        line
    };
    let sent: Vec<Value> = place.programs.chat(0).sent.lock().unwrap().iter().cloned().map(without_number).collect();
    assert_eq!(sent, record.into_iter().filter(|(is_sent, _)| *is_sent).map(|(_, line)| without_number(line)).collect::<Vec<_>>());

    // Its file has each finished piece once, and the next start of Storvald
    // shows the same, with no `claude` until something is said.
    let kept: Vec<Piece> = pieces(&place, &session);
    assert_eq!(kept.iter().filter(|piece| piece.by == Author::You).count(), 7);
    assert_eq!(kept.iter().filter(|piece| piece.by == Author::Tool).count(), 5);
    assert!(kept.iter().all(|piece| piece.at.len() == 19));
    let said: String = talk(&program, &session);
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| !talk(program, &session).is_empty());
    assert_eq!(talk(&again, &session), said);
    assert_eq!(place.programs.chats.lock().unwrap().len(), 1, "nothing starts with Storvald");
    assert_eq!(working_on(&again), ["  Earlier", "    (no name)"]);
    // It opens at its end, once its text is laid out: a frame later on a busy
    // machine.
    until(&mut again, |program| chat_ui(program, &session).scroll_of(CHAT.talk).y > Epx::ZERO);
    press(&mut again, &session, CHAT.prompt);
    say(&mut again, "And now?");
    let claude: ChatProgram = place.programs.chat(1);
    assert_eq!(claude.arg_after("--resume"), place.programs.chat(0).arg_after("--session-id"), "the same conversation");
    assert_eq!(claude.arg_after("--session-id"), None);
    until(&mut again, |_| claude.messages() == ["And now?"]);
}

/// What a row of the questions with choices says, and whether it is picked:
/// `Red: The boss has red.` A question has no plate and is never picked.
fn choices(program: &Program<AppState>, session: &str) -> Vec<(String, bool)> {
    let ui: &PageUi = chat_ui(program, session);
    let is_drawn = |node: &NodeId| ui.layout().expect("laid out").rect(*node).h > Epx::ZERO;
    let says = |row: NodeId| -> Vec<String> { ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Label).filter(is_drawn).filter_map(|node| ui.text_of(node).map(str::to_string)).collect() };
    // The mark of a picked one is filled.
    let is_picked = |row: NodeId| ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Panel).filter(is_drawn).any(|node| ui.page.prop(node, PropKey::Background).is_some());
    ui.rows(CHAT.choice_rows).into_iter().map(|row| (says(row).join(": "), is_picked(row))).collect()
}

/// Presses the choice with the key `key` (`0/1`: the second of the first
/// question).
fn pick(program: &mut Program<AppState>, session: &str, key: &str) {
    let ui: &PageUi = chat_ui(program, session);
    let row: NodeId = ui.rows(CHAT.choice_rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).expect("the choice");
    press(program, session, row);
}

/// Questions with choices, answered by a recorded Claude Code: a press
/// answers one with one choice to make; several are picked and sent, with the
/// person's own words for the one nothing is picked for; "Skip" passes over.
/// What Storvald sends is what the real one understood, and the talk keeps
/// each question with its answer.
#[test]
fn questions_with_choices_are_answered() {
    let place: Place = Place::new("chat_choices", &["main.rs"]);
    let record: Vec<(bool, Value)> = recorded_choices(&place.folder);
    *place.programs.recorded.lock().unwrap() = record.clone();
    let (mut program, session) = with_chat(&place);
    let messages: Vec<String> = record.iter().filter(|(is_sent, line)| *is_sent && line["type"] == "user").map(|(_, line)| line["message"]["content"][0]["text"].as_str().expect("words").to_string()).collect();
    let [color, fruits, music] = messages.try_into().expect("three messages");
    let asks = |program: &Program<AppState>| program.app().chats[0].status() == Some("asks");
    let plain = |text: &str| (text.to_string(), false);

    say(&mut program, &color);
    until(&mut program, asks);
    assert_eq!(label(&program, &session, CHAT.question_title), "Claude asks");
    assert_eq!(choices(&program, &session), [plain("Which color does the boss have?"), plain("Red: The boss has red."), plain("Blue: The boss has blue.")]);
    assert!(!is_there(&program, &session, CHAT.allow) && !is_there(&program, &session, CHAT.answer) && is_there(&program, &session, CHAT.pass_over));
    pick(&mut program, &session, "0");
    assert!(asks(&program), "a press on the question is none");
    pick(&mut program, &session, "0/0");
    until(&mut program, is_at_rest);
    assert!(!is_there(&program, &session, CHAT.question), "answered");
    assert!(talk(&program, &session).ends_with("\n\n- Which color does the boss have? **Red**\n\nRed."), "{}", talk(&program, &session));

    say(&mut program, &fruits);
    until(&mut program, asks);
    press(&mut program, &session, CHAT.answer);
    assert!(asks(&program), "nothing is picked");
    pick(&mut program, &session, "0/0");
    pick(&mut program, &session, "0/2");
    pick(&mut program, &session, "0/1");
    pick(&mut program, &session, "0/2");
    pick(&mut program, &session, "1/0");
    pick(&mut program, &session, "1/1");
    let picked = |program: &Program<AppState>| -> Vec<String> { choices(program, &session).into_iter().filter(|(_, is_picked)| *is_picked).map(|(says, _)| says).collect() };
    assert_eq!(picked(&program), ["Apple: Draw an apple.", "Pear: Draw a pear.", "Pear: The pear is the hero."], "several of the first, the last one pressed of the second");
    pick(&mut program, &session, "1/1");
    assert_eq!(picked(&program).len(), 2, "a second press lets go");
    press(&mut program, &session, CHAT.prompt);
    say(&mut program, "None of these: plum");
    until(&mut program, is_at_rest);
    assert!(talk(&program, &session).contains("\n\n- Which fruits should I draw? **Apple, Pear**\n- Which one is the hero? **None of these: plum**\n\n"), "{}", talk(&program, &session));
    assert_eq!(chat_ui(&program, &session).text_of(CHAT.prompt), Some(""));

    say(&mut program, &music);
    until(&mut program, asks);
    press(&mut program, &session, CHAT.pass_over);
    until(&mut program, is_at_rest);
    assert!(talk(&program, &session).contains("\n\n- Which music should I play? *no answer*\n\n"), "{}", talk(&program, &session));
    assert_eq!(*place.programs.chat(0).sent.lock().unwrap(), record.into_iter().filter(|(is_sent, _)| *is_sent).map(|(_, line)| line).collect::<Vec<_>>());

    // The next question of the old kind has its own buttons again.
    say(&mut program, "Work");
    place.programs.chat(0).say(json!({ "type": "control_request", "request_id": "r1", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo run" } } }));
    until(&mut program, asks);
    assert!(is_there(&program, &session, CHAT.allow) && is_there(&program, &session, CHAT.question_detail) && !is_there(&program, &session, CHAT.choices) && !is_there(&program, &session, CHAT.pass_over));
}

/// What the person says while Claude is at work is queued, a row each, goes once
/// its turn is over, and shows after what Claude said. "Remove" takes one back.
///
/// Red when a message that was taken back is said, or another one is taken.
#[test]
fn a_message_waits_for_the_turn_to_end() {
    let place: Place = Place::new("chat_waits", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "First");
    claude.say(json!({ "type": "stream_event", "event": { "type": "content_block_delta", "delta": { "type": "text_delta", "text": "I will" } } }));
    frame(&mut program);
    say(&mut program, "Second");
    assert_eq!(queued_words(&program, &session), ["Second"]);
    say(&mut program, "Not this one");
    say(&mut program, "Third");
    frame(&mut program);
    let shown: Vec<(String, NodeId)> = queued(&program, &session);
    assert_eq!(shown[1].0, "Not this one");
    press(&mut program, &session, shown[1].1);
    frame(&mut program);
    assert_eq!(queued_words(&program, &session), ["Second", "Third"]);
    assert_eq!(chat_ui(&program, &session).input.focused(), Some(CHAT.prompt), "the next words go in the box");
    assert_eq!(talk(&program, &session), "> First\n\nI will");
    until(&mut program, |_| claude.messages() == ["First"]);
    for line in reply("I will do it.") {
        claude.say(line);
    }
    frame(&mut program);
    assert_eq!(talk(&program, &session), "> First\n\nI will do it.\n\n> Second  \n>   \n> Third");
    until(&mut program, |_| claude.messages() == ["First", "Second\n\nThird"]);
    assert!(queued(&program, &session).is_empty() && !is_there(&program, &session, CHAT.queued_list));
}

/// Esc while Claude works asks first, and a second Esc stops Claude. Any other
/// key takes the question away and does what it does, and so does the end of
/// the turn.
///
/// Red when one Esc, pressed by mistake, stops Claude, or a key pressed long
/// after the first Esc leaves the next one to stop Claude.
#[test]
fn esc_twice_stops_claude() {
    let place: Place = Place::new("chat_esc", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let asks = |program: &Program<AppState>| is_there(program, &session, CHAT.stop_asked);
    let stops = || claude.sent.lock().unwrap().iter().filter(|line| line["request"]["subtype"] == "interrupt").count();
    let esc = |program: &mut Program<AppState>| {
        assert!(program.back());
        frame(program);
    };
    say(&mut program, "Work");
    until(&mut program, |_| claude.messages() == ["Work"]);
    let talk_place: RectEpx = place_of(&program, &session, CHAT.talk_area);
    esc(&mut program);
    assert!(asks(&program) && stops() == 0);
    assert_eq!((label(&program, &session, CHAT.stop_asked).as_str(), place_of(&program, &session, CHAT.talk_area)), ("Press Esc again to stop, any other key to dismiss", talk_place), "and nothing moves");

    for (key, mods) in [(Key::Char('a'), Mods::NONE), (Key::Left, Mods::NONE), (Key::Home, SHIFT), (Key::Char('c'), Mods::CTRL), (Key::F(5), Mods::NONE)] {
        program.key(key, mods);
        frame(&mut program);
        assert!(!asks(&program), "{key:?} takes it away");
        esc(&mut program);
        assert!(asks(&program) && stops() == 0, "the next Esc is a first one again, after {key:?}");
    }
    assert_eq!(typed(&program, &session), "a", "a letter is typed too");
    // Another window has the keyboard: whoever comes back presses twice.
    program.focus_lost();
    frame(&mut program);
    assert!(!asks(&program));

    esc(&mut program);
    esc(&mut program);
    assert!(!asks(&program));
    until(&mut program, |_| stops() == 1);
    esc(&mut program);
    assert!(!asks(&program) && stops() == 1, "it stops already");
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut program, is_at_rest);

    // The turn ends by itself.
    say(&mut program, "More");
    until(&mut program, |_| claude.messages().len() == 2);
    esc(&mut program);
    assert!(asks(&program));
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut program, is_at_rest);
    frame(&mut program);
    assert!(!asks(&program), "nothing is left to stop");
}

/// A chat whose tab is closed while Claude works goes on to the end of the
/// turn, is kept, and shows whole when it is opened again; its program then
/// ends. One at rest ends with its tab.
#[test]
fn a_closed_tab_stops_no_work() {
    let place: Place = Place::new("chat_closed", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let close = |program: &mut Program<AppState>| {
        program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
        frame(program);
        frame(program);
    };
    say(&mut program, "Work");
    close(&mut program);
    assert!(page(&program).open_files().is_empty(), "the tab is closed");
    assert_eq!(working_on(&program), ["  New session [busy]"], "it goes on");
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut program, |_| claude.is_let_go.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(pieces(&place, &session).iter().map(|piece| (piece.by, piece.text.as_str())).collect::<Vec<_>>(), [(Author::You, "Work"), (Author::Claude, "Done.")]);
    until(&mut program, |program| working_on(program) == ["  Earlier", "    (no name)"]);

    // A press on its row shows it as it was.
    open_earlier(&mut program);
    tap(&mut program, &RowKey::EarlierSession(session.clone()));
    until(&mut program, |program| talk(program, &session) == "> Work\n\nDone.");
    assert_eq!(place.programs.chats.lock().unwrap().len(), 1, "a look starts nothing");
    say(&mut program, "More");
    let before: ChatProgram = claude;
    let claude: ChatProgram = place.programs.chat(1);
    before.end("late");
    for line in reply("Yes.") {
        claude.say(line);
    }
    until(&mut program, is_at_rest);
    assert_eq!(talk(&program, &session), "> Work\n\nDone.\n\n> More\n\nYes.", "what the program that was let go of said last is not heard");
    close(&mut program);
    until(&mut program, |_| claude.is_let_go.load(std::sync::atomic::Ordering::Relaxed));
}

/// A `claude` that ends by itself says why in the chat, and the next message
/// starts another on the same conversation. A turn that could not go on says
/// why too.
#[test]
fn a_program_that_ends_says_why() {
    let place: Place = Place::new("chat_ended", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Work");
    claude.say(json!({ "type": "result", "subtype": "success", "is_error": true, "result": "API Error: overloaded" }));
    frame(&mut program);
    assert!(talk(&program, &session).ends_with("> Work\n\n*Claude Code could not go on: API Error: overloaded*"), "{}", talk(&program, &session));
    say(&mut program, "Again");
    claude.say(json!({ "type": "stream_event", "event": { "type": "content_block_delta", "delta": { "type": "text_delta", "text": "Here:\n```rust\nfn x() {}" } } }));
    claude.end("error: out of memory");
    until(&mut program, |program| working_on(program) == ["  Earlier", "    (no name)"]);
    assert!(talk(&program, &session).ends_with("> Again\n\nHere:\n```rust\nfn x() {}\n```\n\n*Claude Code ended: error: out of memory*"), "its open block of code is closed: {}", talk(&program, &session));
    say(&mut program, "Go on");
    assert!(place.programs.chat(1).arg_after("--resume").is_some());
    assert_eq!(pieces(&place, &session).iter().filter(|piece| piece.by == Author::Storvald).count(), 2);
}

/// Claude Code deletes a conversation nobody used for a month. The chat says
/// so, and its message starts a new one, with no second press. One that waits
/// when a program ends goes to the next program too.
#[test]
fn a_conversation_that_is_gone_starts_anew() {
    let place: Place = Place::new("chat_gone", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    say(&mut program, "Work");
    for line in reply("Done.") {
        place.programs.chat(0).say(line);
    }
    until(&mut program, is_at_rest);
    place.programs.chat(0).end("");
    until(&mut program, |program| program.app().chats.iter().all(|chat| !chat.is_running()));

    say(&mut program, "More");
    let (before, gone): (ChatProgram, ChatProgram) = (place.programs.chat(0), place.programs.chat(1));
    assert!(gone.arg_after("--resume").is_some());
    gone.say(json!({ "type": "result", "subtype": "error_during_execution", "is_error": true, "num_turns": 0 }));
    gone.end("No conversation found with session ID: 1");
    until(&mut program, |_| place.programs.chats.lock().unwrap().len() == 3);
    let anew: ChatProgram = place.programs.chat(2);
    assert_eq!((anew.arg_after("--session-id"), anew.arg_after("--resume")), (before.arg_after("--session-id"), None));
    until(&mut program, |_| anew.messages() == ["More"]);
    frame(&mut program);
    assert!(talk(&program, &session).ends_with("> More\n\n*Claude Code does not have this conversation any more. It starts a new one, and does not know what is above.*\n\n> More"), "{}", talk(&program, &session));
    assert!(queued(&program, &session).is_empty());

    say(&mut program, "And then");
    assert_eq!(queued_words(&program, &session), ["And then"]);
    anew.end("error: out of memory");
    until(&mut program, |_| place.programs.chats.lock().unwrap().len() == 4);
    let next: ChatProgram = place.programs.chat(3);
    assert!(next.arg_after("--resume").is_some());
    until(&mut program, |_| next.messages() == ["And then"]);
}

/// A chat begun anew (`/clear`) keeps its one row in "Working on", and its
/// session keeps the new conversation: its next program goes on with that one.
///
/// Red when the chat shows twice, once by its own word and once as the
/// conversation Claude Code lists under the new id, or when its next program
/// goes on with the conversation from before `/clear`.
#[test]
fn a_chat_begun_anew_keeps_one_row_and_its_new_conversation() {
    let place: Place = Place::new("chat_begun_anew", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let first: String = claude.arg_after("--session-id").expect("a new conversation");
    say(&mut program, "Work");
    claude.say(json!({ "type": "system", "subtype": "init", "session_id": first }));
    reply("Done.").into_iter().for_each(|line| claude.say(line));
    until(&mut program, is_at_rest);
    // Claude Code begins a turn after `/clear` under a new id, and says nothing in it.
    say(&mut program, "/clear");
    claude.say(json!({ "type": "system", "subtype": "init", "session_id": "after-clear" }));
    claude.say(json!({ "type": "result", "subtype": "success", "is_error": false }));
    until(&mut program, is_at_rest);

    // Claude Code lists the chat under its new id. The session in a terminal
    // elsewhere says when that list was taken in.
    place.programs.set_live(&[(100, "after-clear", Some("Work"), "idle", &place.folder), (7, "other", Some("Other"), "idle", &place.folder)]);
    until(&mut program, |program| working_on(program).iter().any(|row| row.contains("Other")));
    assert_eq!(working_on(&program), ["  Work [idle]", "  Other [idle]"], "one row for the chat, under the name Claude Code lists it by");
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(place.folder.join(".storvald/sessions").join(&session).join("session.json")).expect("the session's file")).expect("JSON");
    assert_eq!(kept["conversations"], json!([first, "after-clear"]));

    place.programs.set_live(&[]);
    claude.end("");
    until(&mut program, |program| program.app().chats.iter().all(|chat| !chat.is_running()));
    say(&mut program, "More");
    assert_eq!(place.programs.chat(1).arg_after("--resume").as_deref(), Some("after-clear"), "the conversation since `/clear`");
}

/// A conversation held in VS Code goes on as a chat: what was said at its end
/// shows once, a message goes on with it, and what is said in VS Code
/// meanwhile is there at the next look. While VS Code has it open no message
/// goes from here, and the words stay in the box.
#[test]
fn a_conversation_held_elsewhere_goes_on_here() {
    let place: Place = Place::new("chat_elsewhere", &["main.rs"]);
    place.programs.in_vs_code.lock().unwrap().push(7);
    let mut lines: Vec<Value> = vec![said_elsewhere("user", "Make the boss fire", "2026-12-15T09:12:08.254Z"), said_elsewhere("assistant", "It fires.", "2026-12-15T09:13:08.254Z")];
    place.keep_conversation("a-1", &lines);
    place.keep_conversation("b-2", &[json!({ "type": "user", "of": "a later version" })]);
    let mut program: Program<AppState> = place.start_and_look();
    until(&mut program, |program| working_on(program).len() == 3);
    open_earlier(&mut program);
    tap(&mut program, &RowKey::Conversation("a-1".to_string()));
    let [session] = place.sessions().try_into().expect("one session's folder");
    until(&mut program, |program| talk(program, &session) == "> Make the boss fire\n\nIt fires.");
    assert!(chat_ui(&program, &session).scroll_of(CHAT.talk).y == Epx::ZERO && !is_there(&program, &session, CHAT.nothing_said));

    place.programs.set_live(&[(7, "a-1", None, "idle", &place.folder)]);
    say(&mut program, "Faster");
    until(&mut program, |program| label(program, &session, CHAT.problem).contains("is open in VS Code"));
    assert_eq!(typed(&program, &session), "Faster");
    assert!(place.programs.chats.lock().unwrap().is_empty());
    place.programs.set_live(&[]);
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program);
    let claude: ChatProgram = place.programs.chat(0);
    assert_eq!(claude.arg_after("--resume").as_deref(), Some("a-1"));
    until(&mut program, |_| claude.messages() == ["Faster"]);
    for line in reply("Faster now.") {
        claude.say(line);
    }
    until(&mut program, is_at_rest);
    claude.end("");
    until(&mut program, |program| program.app().chats.iter().all(|chat| !chat.is_running()));

    // Somebody goes on with it in VS Code: its file has all of it, what was
    // said here too.
    let soon = |seconds: i64| jiff_text(seconds);
    lines.extend([said_elsewhere("user", "Faster", &soon(-1)), said_elsewhere("assistant", "Faster now.", &soon(0)), said_elsewhere("user", "And louder", &soon(60)), said_elsewhere("assistant", "Louder.", &soon(90))]);
    place.keep_conversation("a-1", &lines);
    let file: PathBuf = storvald::conversations::file_of(&place.claude, &place.folder, "a-1").expect("its file");
    std::fs::File::options().append(true).open(file).and_then(|file| file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(90))).expect("its time can be set");
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| talk(program, &session).ends_with("Louder."));
    assert_eq!(talk(&again, &session), "> Make the boss fire\n\nIt fires.\n\n> Faster\n\nFaster now.\n\n> And louder\n\nLouder.");
    let kept: usize = pieces(&place, &session).len();
    drop(again);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| talk(program, &session).ends_with("Louder."));
    assert_eq!((pieces(&place, &session).len(), kept), (6, 6), "once each");

    // One nothing can be read of says where its words are, and goes on.
    until(&mut again, |program| working_on(program).len() == 3);
    tap(&mut again, &RowKey::Conversation("b-2".to_string()));
    let other: String = place.sessions().into_iter().find(|folder| *folder != session).expect("a second session");
    until(&mut again, |program| talk(program, &other).contains("is in Claude Code"));
    say(&mut again, "Go on");
    assert_eq!(place.programs.chat(1).arg_after("--resume").as_deref(), Some("b-2"));
}

/// A press on a session's row opens its chat as a file that is looked at: the
/// next press takes its place, and what was made for the look goes with it. A
/// letter typed in the chat keeps it, and so does a double press on its row.
/// A look leaves the row as it was: the second press lands on it too.
/// Each session's row has Claude's icon.
///
/// Red when each press opens one more tab, a look leaves a session in the
/// project, a chat that is typed in gives way to the next press, or a row has
/// no icon.
#[test]
fn a_press_on_a_session_is_a_look() {
    let place: Place = Place::new("chat_look", &["main.rs"]);
    for (id, words) in [("a-1", "Make the boss fire"), ("c-3", "Draw the moon")] {
        place.keep_conversation(id, &[said_elsewhere("user", words, "2026-12-15T09:12:08.254Z"), said_elsewhere("assistant", "Done.", "2026-12-15T09:13:08.254Z")]);
    }
    let mut program: Program<AppState> = place.start_and_look();
    until(&mut program, |program| working_on(program).len() == 3);
    open_earlier(&mut program);
    let conversation = |id: &str| RowKey::Conversation(id.to_string());
    let has_row = |program: &Program<AppState>, key: &RowKey| page(program).side_rows().iter().any(|row| row.key == *key);
    let picked = |program: &Program<AppState>| tree_ui(program).selected_keys(TREE.lists);
    let rows: Vec<RowKey> = page(&program).side_rows().iter().filter(|row| matches!(row.key, RowKey::Conversation(_))).map(|row| row.key.clone()).collect();
    assert_eq!(rows.len(), 2);
    for key in &rows {
        let ui: &PageUi = tree_ui(&program);
        let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).expect("its row");
        let icons: Vec<_> = ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Image && tree_rect(&program, *node).w > Epx::ZERO).map(|node| ui.kept.frame().look().prop(&ui.page, node, PropKey::Source)).collect();
        assert_eq!(icons, [Some(PropValue::VImage(storvald::ui::assets::icons::CLAUDE))], "{key:?}");
    }

    tap(&mut program, &conversation("a-1"));
    let [first] = place.sessions().try_into().expect("one session's folder");
    until(&mut program, |program| talk(program, &first).contains("Make the boss fire"));
    assert_eq!((page(&program).open_files(), page(&program).temporary_files()), (&[chat_path(&first)][..], &[chat_path(&first)][..]), "looked at");
    assert_eq!(picked(&program), [ItemKey::from(&conversation("a-1"))], "its row stays the one it was");
    tap(&mut program, &conversation("c-3"));
    let [second] = place.sessions().try_into().expect("the first one's folder went with its tab");
    until(&mut program, |program| talk(program, &second).contains("Draw the moon"));
    assert_eq!(page(&program).open_files(), [chat_path(&second)], "in the same tab");
    assert!(has_row(&program, &conversation("a-1")), "held where it was");
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    assert_eq!((page(&program).open_files(), place.sessions().len()), (&["main.rs".to_string()][..], 0), "a file takes its place too");

    // Typed in.
    tap(&mut program, &conversation("a-1"));
    let [first] = place.sessions().try_into().expect("one session's folder");
    until(&mut program, |program| talk(program, &first).contains("Make the boss fire"));
    program.key(Key::Char('F'), Mods::NONE);
    frame(&mut program);
    assert!(page(&program).temporary_files().is_empty(), "kept");
    assert_eq!(picked(&program), [ItemKey::from(&RowKey::EarlierSession(first.clone()))], "a session of the project now");
    assert!(!has_row(&program, &conversation("a-1")));
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    assert_eq!(page(&program).open_files(), [chat_path(&first), "main.rs".to_string()]);
    assert_eq!(chat_ui(&program, &first).text_of(CHAT.prompt), Some("F"));

    // Looked at, left for a kept one, and come back to.
    tap(&mut program, &conversation("c-3"));
    let looked_at: Vec<String> = page(&program).open_files().to_vec();
    tap(&mut program, &RowKey::EarlierSession(first.clone()));
    tap(&mut program, &conversation("c-3"));
    assert_eq!((page(&program).open_files(), place.sessions().len()), (&looked_at[..], 2), "the chat it has");
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    assert_eq!(place.sessions(), std::slice::from_ref(&first));

    // A double press.
    let at: PointEpx = row_rect(&program, &conversation("c-3")).center();
    for t in [1000.0, 1000.2] {
        program.touch(Phase::Down, at, t);
        program.touch(Phase::Up, at, t + 0.05);
        frame(&mut program);
    }
    let kept: String = place.sessions().into_iter().find(|session| *session != first).expect("a second session");
    assert_eq!((page(&program).open_files(), page(&program).temporary_files().len()), (&[chat_path(&first), chat_path(&kept)][..], 0), "kept by the second press");
    assert_eq!(picked(&program), [ItemKey::from(&RowKey::EarlierSession(kept))]);
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    assert_eq!((page(&program).open_files().len(), place.sessions().len()), (3, 2));
}

/// A chat closed before anything was said leaves no row and no folder.
#[test]
fn a_chat_nothing_was_said_in_goes_with_its_tab() {
    let place: Place = Place::new("chat_unused", &["main.rs"]);
    let (mut program, _) = with_chat(&place);
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program);
    until(&mut program, |program| working_on(program).is_empty());
    assert!(place.sessions().is_empty() && page(&program).open_files().is_empty());
    until(&mut program, |_| place.programs.chat(0).is_let_go.load(std::sync::atomic::Ordering::Relaxed));
}

/// A link in the talk opens its file in a pane, at the line it names; the
/// name Claude Code gives a chat with none is its tab's and its row's.
#[test]
fn a_link_opens_its_file_and_a_name_is_taken() {
    let place: Place = Place::new("chat_link", &["main.rs"]);
    std::fs::write(place.folder.join("main.rs"), "one\ntwo\nthree\n").expect("the file can be written");
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Work");
    until(&mut program, |_| !claude.asked_for_a_name.lock().unwrap().is_empty());
    let asked: Value = claude.asked_for_a_name.lock().unwrap()[0].clone();
    assert_eq!(asked["request"], json!({ "subtype": "generate_session_title", "description": "Work", "persist": true }));
    claude.say(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": asked["request_id"], "response": { "title": "Boss fight" } } }));
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t", "name": "Edit", "input": { "file_path": place.folder.join("main.rs").display().to_string() } }] } }));
    frame(&mut program);
    assert!(talk(&program, &session).ends_with("\n\n- [tool_running] Edit [main.rs](</main.rs>)"), "{}", talk(&program, &session));
    claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "content": "ok" }] }, "tool_use_result": { "structuredPatch": [{ "oldStart": 3, "oldLines": 1, "newStart": 3, "newLines": 1, "lines": ["-3", "+three"] }] } }));
    claude.say(json!({ "type": "result", "subtype": "success", "is_error": false }));
    until(&mut program, |program| working_on(program) == ["  Boss fight [idle]"]);
    assert_eq!(tab_titles(&program), ["Boss fight"]);

    // "Edit main.rs:3", a line of a list: somewhere down the talk's left.
    let talk: RectEpx = place_of(&program, &session, CHAT.talk);
    for down in (0..40).map(|step| Epx(6.0) * step as f32) {
        tap_at(&mut program, PointEpx { x: talk.x + Epx(90.0), y: talk.y + down });
        if page(&program).open_files().len() == 2 {
            break;
        }
    }
    assert_eq!(page(&program).open_files(), [chat_path(&session), "main.rs".to_string()], "the link opens its file");
}

/// A chat that cannot start says why over its box, and the words stay in it.
#[test]
fn a_chat_that_cannot_start_keeps_the_words() {
    let place: Place = Place::new("chat_refused", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    say(&mut program, "Work");
    place.programs.chat(0).end("");
    until(&mut program, |program| program.app().chats.iter().all(|chat| !chat.is_running()));
    std::fs::remove_file(place.folder.join(".storvald/sessions").join(&session).join("session.json")).expect("the person deleted it");
    say(&mut program, "More");
    until(&mut program, |program| label(program, &session, CHAT.problem).contains("no session any more"));
    assert_eq!(typed(&program, &session), "More");
}

/// What is typed in a chat's box and not sent is there at the next start of
/// Storvald, however this one ended: a second after the last letter it lies
/// in the session's folder. Words that were sent do not come back.
///
/// Red when the words are lost with the program, when they are written at
/// each letter, or when the next start has words that were sent.
#[test]
fn words_not_sent_outlive_a_storvald_that_is_ended() {
    const WORDS: &str = "Make the boss\nfire";
    let place: Place = Place::new("chat_draft", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let draft = || std::fs::read_to_string(place.folder.join(".storvald/sessions").join(&session).join(DRAFT_FILE_NAME)).ok();
    let type_words = |program: &mut Program<AppState>, words: &str| {
        for letter in words.chars() {
            program.key(if letter == '\n' { Key::Enter } else { Key::Char(letter) }, if letter == '\n' { SHIFT } else { Mods::NONE });
        }
    };
    type_words(&mut program, WORDS);
    for _ in 0..40 {
        frame(&mut program);
    }
    assert_eq!((typed(&program, &session).as_str(), draft()), (WORDS, None), "not at each letter");
    until(&mut program, |_| draft().as_deref() == Some(WORDS));

    // Ended by force: the program hears nothing of its end. Its tabs were
    // written when the window lost the keyboard last.
    type_words(&mut program, "!");
    program.focus_lost();
    assert_eq!(draft().as_deref(), Some("Make the boss\nfire!"), "at once when another window takes the keyboard");
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| pane_of(program, &session).is_some() && typed(program, &session) == "Make the boss\nfire!");

    // Sent: nothing waits any more.
    press(&mut again, &session, CHAT.prompt);
    program_says_it(&mut again);
    assert_eq!((typed(&again, &session).as_str(), draft()), ("", None), "sent words are gone from the file at once");
    // Claude's program may start only now: a message waits for it, and is
    // written as it is said (docs/todo-claude.md/CL78).
    let talk_file: PathBuf = place.folder.join(chat_path(&session));
    until(&mut again, |_| std::fs::read_to_string(&talk_file).is_ok_and(|talk| talk.contains("Make the boss")));
    again.quitting();
    drop(again);
    let mut last: Program<AppState> = place.start();
    until(&mut last, |program| pane_of(program, &session).is_some() && !talk(program, &session).is_empty());
    assert_eq!(typed(&last, &session), "");
}

/// A message sent while Claude's program still starts is back in the box at the
/// next start of Storvald, over what was typed after it, when this one was
/// ended by force meanwhile. Once Claude has it, it does not come back.
///
/// Red when the message is lost: the chat opens again without it, and the box
/// is empty.
#[test]
fn a_message_sent_before_claude_started_outlives_a_storvald_that_is_ended() {
    let place: Place = Place::new("chat_queued", &["main.rs"]);
    let start = place.programs.starts.lock().unwrap();
    let (mut program, session) = with_chat_that_starts(&place);
    say(&mut program, "Make the boss fire");
    say(&mut program, "Twice");
    for letter in "then".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    assert_eq!(queued_words(&program, &session), ["Make the boss fire", "Twice"]);
    program.focus_lost();
    drop(program);

    // Not said by itself: the person sees it, and sends it.
    const BACK: &str = "Make the boss fire\n\nTwice\n\nthen";
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| pane_of(program, &session).is_some() && typed(program, &session) == BACK);
    assert_eq!((queued_words(&again, &session), pieces(&place, &session).len()), (Vec::new(), 0));
    // Kept as typed words are, from here on: they come back once.
    drop(again);
    let mut third: Program<AppState> = place.start();
    until(&mut third, |program| pane_of(program, &session).is_some() && typed(program, &session) == BACK);
    press(&mut third, &session, CHAT.prompt);
    program_says_it(&mut third);
    // Its row over the box has one line.
    assert_eq!((typed(&third, &session), queued_words(&third, &session)), (String::new(), vec!["Make the boss fire Twice then".to_string()]));

    drop(start);
    until(&mut third, |_| pieces(&place, &session).iter().any(|piece| piece.text == BACK));
    third.quitting();
    drop(third);
    let mut last: Program<AppState> = place.start();
    until(&mut last, |program| pane_of(program, &session).is_some() && !talk(program, &session).is_empty());
    assert_eq!(typed(&last, &session), "", "Claude has it");
}

/// A message that waits for Claude's turn to end is back in the box after the
/// window was closed for good: Claude's program ends with the window.
///
/// Red when the message is lost.
#[test]
fn a_message_that_waits_for_claude_outlives_the_window() {
    let place: Place = Place::new("chat_queued_at_work", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    say(&mut program, "Work");
    say(&mut program, "Then the boss");
    assert_eq!(queued_words(&program, &session), ["Then the boss"]);
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| pane_of(program, &session).is_some() && !talk(program, &session).is_empty());
    until(&mut again, |program| typed(program, &session) == "Then the boss");
    assert_eq!(talk(&again, &session), "> Work");
}

/// Presses Enter in the chat's box, which has the keyboard.
fn program_says_it(program: &mut Program<AppState>) {
    program.key(Key::Enter, Mods::NONE);
    frame(program);
    frame(program);
}

/// A line a crash tore is passed over, and what comes next is a line of its
/// own.
#[test]
fn a_torn_line_costs_itself_alone() {
    let place: Place = Place::new("chat_torn", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    say(&mut program, "Work");
    for line in reply("Done.") {
        place.programs.chat(0).say(line);
    }
    until(&mut program, is_at_rest);
    program.quitting();
    drop(program);
    let file: PathBuf = place.folder.join(chat_path(&session));
    let whole: String = std::fs::read_to_string(&file).expect("the chat");
    std::fs::write(&file, format!("{whole}{{\"at\":\"2026-12-18T22:1")).expect("written");
    let mut program: Program<AppState> = place.start();
    until(&mut program, |program| talk(program, &session) == "> Work\n\nDone.");
    press(&mut program, &session, CHAT.prompt);
    say(&mut program, "More");
    until(&mut program, |_| pieces(&place, &session).len() == 3);
    assert_eq!(pieces(&place, &session).iter().map(|piece| piece.text.as_str()).collect::<Vec<_>>(), ["Work", "Done.", "More"]);
}

/// Stop while Claude asks: it is answered with no, and the question goes.
#[test]
fn a_stop_answers_what_is_asked() {
    let place: Place = Place::new("chat_stop", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Work");
    for (id, command) in [("r1", "cargo run"), ("r2", "cargo test")] {
        claude.say(json!({ "type": "control_request", "request_id": id, "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": command } } }));
    }
    frame(&mut program);
    frame(&mut program);
    assert_eq!(label(&program, &session, CHAT.more_questions), "and 1 more");
    press(&mut program, &session, CHAT.stop);
    assert!(!is_there(&program, &session, CHAT.question));
    assert_eq!(doing_words(&program, &session), "Stopping…");
    let is_all_sent = |_: &Program<AppState>| claude.sent.lock().unwrap().len() == 4;
    until(&mut program, is_all_sent);
    let sent: Vec<Value> = claude.sent.lock().unwrap().clone();
    assert_eq!(sent[1..3].iter().map(|line| (&line["response"]["request_id"], &line["response"]["response"]["behavior"])).collect::<Vec<_>>(), [(&json!("r1"), &json!("deny")), (&json!("r2"), &json!("deny"))]);
    assert_eq!(sent[3]["request"]["subtype"], "interrupt");
}

/// The end of a talk stays in view as it grows, from the first line that does
/// not fit; a person who scrolled up stays where they read.
///
/// Red when the talk stays at its start, as a Document that fit does.
#[test]
fn the_end_of_the_talk_stays_in_view() {
    let place: Place = Place::new("chat_end", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Count");
    let scroll = |program: &Program<AppState>| chat_ui(program, &session).scroll_of(CHAT.talk).y;
    let lines = |program: &mut Program<AppState>, from: usize, to: usize| {
        for number in from..to {
            claude.say(json!({ "type": "stream_event", "event": { "type": "content_block_delta", "delta": { "type": "text_delta", "text": format!("{number}\n\n") } } }));
            frame(program);
        }
        frame(program);
    };
    lines(&mut program, 0, 5);
    assert_eq!(scroll(&program), Epx::ZERO, "it all fits");
    lines(&mut program, 5, 60);
    let (at_60, height) = (scroll(&program), place_of(&program, &session, CHAT.talk).h);
    assert!(at_60 > Epx(60.0 * 20.0) - height, "{at_60:?}");
    claude.say(json!({ "type": "control_request", "request_id": "r", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo run" } } }));
    frame(&mut program);
    frame(&mut program);
    let (asked, lower) = (scroll(&program), place_of(&program, &session, CHAT.talk).h);
    // The line that says what Claude does is gone from under the words.
    let line: f32 = 40.0;
    assert!(!is_there(&program, &session, CHAT.doing_line) && lower < height - Epx(60.0) && (asked.0 - at_60.0 - (height.0 - lower.0 - line)).abs() < 2.0, "a question takes room at its top: {at_60:?} {asked:?}, {height:?} {lower:?}");
    assert_eq!(chat_ui(&program, &session).source_of(CHAT.question_detail), Some("```\ncargo run\n```"));
    // While the next words arrive: they do not hold the wheel back.
    lines(&mut program, 60, 70);
    claude.say(json!({ "type": "control_cancel_request", "request_id": "r" }));
    lines(&mut program, 70, 80);
    assert_eq!(place_of(&program, &session, CHAT.talk).h, height, "the question is gone");
    let before: Epx = scroll(&program);
    assert!(before > asked + Epx(20.0 * 10.0));
    claude.say(json!({ "type": "stream_event", "event": { "type": "content_block_delta", "delta": { "type": "text_delta", "text": "more\n\n" } } }));
    program.wheel(place_of(&program, &session, CHAT.talk).center(), 3.0, Mods::NONE);
    frame(&mut program);
    assert!(scroll(&program) < before - Epx(60.0), "{:?}", scroll(&program));
    program.wheel(place_of(&program, &session, CHAT.talk).center(), 1000.0, Mods::NONE);
    lines(&mut program, 80, 90);
    assert_eq!(scroll(&program), Epx::ZERO, "the person reads its start");
    say(&mut program, "Stop there");
    assert!(scroll(&program) > before, "who says something sees the end");
}

/// The box to write in grows with its lines up to its tallest, then the
/// wheel moves them: a click after a turn up writes in the first line.
#[test]
fn the_box_grows_and_the_wheel_moves_its_lines() {
    let place: Place = Place::new("chat_box", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let height = |program: &Program<AppState>| place_of(program, &session, CHAT.prompt).h;
    let one_line: Epx = height(&program);
    for line in 0..20 {
        program.key(Key::Char('a'), Mods::NONE);
        program.key(Key::Enter, SHIFT);
        if line == 2 {
            frame(&mut program);
            assert!(height(&program) > one_line && height(&program) < Epx(220.0), "{:?}", height(&program));
        }
    }
    frame(&mut program);
    assert_eq!(height(&program), Epx(220.0));
    let field: RectEpx = place_of(&program, &session, CHAT.prompt);
    program.wheel(field.center(), 100.0, Mods::NONE);
    frame(&mut program);
    tap_at(&mut program, PointEpx { x: field.x + field.w - Epx(20.0), y: field.y + Epx(14.0) });
    program.key(Key::Char('b'), Mods::NONE);
    assert!(chat_ui(&program, &session).text_of(CHAT.prompt).expect("text").starts_with("ab\na\na\n"));
}

/// Real programs: each line goes there and back, the end comes last, and one
/// that fails or is not there says why.
#[test]
fn a_program_is_spoken_with_in_lines() {
    let start = |program: &str, args: &[&str]| ProgramStart { program: program.into(), args: args.iter().map(|arg| arg.to_string()).collect(), folder: std::env::temp_dir(), left_out: Vec::new() };
    let run = |start: ProgramStart, lines: &[&str]| -> Vec<FromProgram> {
        let (say, said) = std::sync::mpsc::channel();
        let to_program = OsPrograms::default().start_piped(
            "chat",
            start,
            Box::new(move |what| {
                let _ = say.send(what);
            }),
        );
        for line in lines {
            to_program.send(line.to_string()).expect("it takes lines");
        }
        drop(to_program);
        let mut heard: Vec<FromProgram> = Vec::new();
        while !matches!(heard.last(), Some(FromProgram::Ended(_))) {
            heard.push(said.recv_timeout(std::time::Duration::from_secs(20)).expect("it ends once nothing more comes"));
        }
        heard
    };
    let (echo, fail) = if cfg!(windows) { (start("findstr", &["^"]), start("cmd", &["/C", "echo broken 1>&2 & exit 3"])) } else { (start("cat", &[]), start("sh", &["-c", "echo broken >&2; exit 3"])) };
    let line = |text: &str| FromProgram::Line(text.to_string());
    assert_eq!(run(echo, &["{\"a\":1}", "second"]), [line("{\"a\":1}"), line("second"), FromProgram::Ended(String::new())]);
    assert_eq!(run(fail, &[]), [FromProgram::Ended("broken".to_string())]);
    let missing: Vec<FromProgram> = run(start("no-such-program", &[]), &["words"]);
    assert!(matches!(missing.as_slice(), [FromProgram::Ended(why)] if why.starts_with("no-such-program: ")), "{missing:?}");
}

/// Under the box stands which Claude answers and how hard it thinks, and how
/// full its memory of the chat is: at the start with nothing said, within a
/// turn as it reads more, and after each turn, when the model may be another.
/// The box stays where it is as the line comes, and the line stays once the
/// program has ended.
///
/// Red when Claude is not asked at the start or after a turn.
#[test]
fn a_line_says_who_answers_and_how_full_its_memory_is() {
    let place: Place = Place::new("chat_about_claude", &["main.rs"]);
    let about = |model: &'static str, effort: Option<&'static str>, tokens: u64| Some(AboutClaude { model, effort, tokens, room: 600_000 });
    *place.programs.about_claude.lock().unwrap() = about("claude-opus-5-6", Some("xhigh"), 34_385);
    let (mut program, session) = with_chat(&place);
    let line = |program: &Program<AppState>| [CHAT.model.node(), CHAT.context_use.node(), CHAT.context_nearly_full.node()].map(|node| label(program, &session, node));
    let says = |program: &mut Program<AppState>, wanted: [&str; 3]| until(program, |program| line(program) == wanted);
    says(&mut program, ["Opus 5.6 · Extra High", "Context 6%", ""]);
    let send: RectEpx = place_of(&program, &session, CHAT.send);

    say(&mut program, "Which color is it?");
    let claude: ChatProgram = place.programs.chat(0);
    until(&mut program, |_| claude.messages().len() == 1);
    let [mut red, end] = reply("Red");
    red["message"]["usage"] = json!({ "input_tokens": 2, "cache_creation_input_tokens": 90_000, "cache_read_input_tokens": 29_998, "output_tokens": 60_000 });
    claude.say(red);
    says(&mut program, ["Opus 5.6 · Extra High", "Context 30%", ""]);
    *place.programs.about_claude.lock().unwrap() = about("claude-haiku-5-5", None, 480_000);
    claude.say(end);
    says(&mut program, ["Haiku 5.5", "", "Context 80%"]);

    claude.end("");
    until(&mut program, |program| !program.app().chats[0].is_running());
    frame(&mut program);
    assert_eq!(line(&program), ["Haiku 5.5", "", "Context 80%"]);
    assert_eq!(place_of(&program, &session, CHAT.send), send, "the box stays where it is");
}

/// The rows of the models and of the efforts.
fn model_rows(ui: &PageUi) -> Vec<NodeId> {
    [ui.runtime.items(&ui.page, CHAT.models), ui.runtime.items(&ui.page, CHAT.efforts)].concat()
}

/// The open list of models and efforts, top to bottom: each row's words, and
/// whether it has the check mark.
fn model_list(program: &Program<AppState>, session: &str) -> Vec<(String, bool)> {
    let ui: &PageUi = chat_ui(program, session);
    if !ui.runtime.is_menu_open() {
        return Vec::new();
    }
    model_rows(ui).into_iter().filter(|row| ui.layout().expect("laid out").rect(*row).h > Epx::ZERO).map(|row| (ui.text_of(row).unwrap_or_default().to_string(), ui.is_checked(row))).collect()
}

/// Presses the row `words` of the open list.
fn pick_model(program: &mut Program<AppState>, session: &str, words: &str) {
    let ui: &PageUi = chat_ui(program, session);
    let row: NodeId = model_rows(ui).into_iter().find(|row| ui.text_of(*row) == Some(words)).unwrap_or_else(|| panic!("no row {words}"));
    press(program, session, row);
    frame(program);
}

fn rows(rows: &[(&str, bool)]) -> Vec<(String, bool)> {
    rows.iter().map(|(words, is_picked)| (words.to_string(), *is_picked)).collect()
}

/// A press on the model's name opens the models and how hard this one can
/// think. A pick answers from the next words on, in this session: now, and
/// when its program starts again. One that Claude Code refuses is taken back.
///
/// Red when a pick is lost with the program, or a model keeps an effort it
/// does not have.
#[test]
fn the_model_and_its_effort_are_picked_from_a_list() {
    let place: Place = Place::new("chat_models", &["main.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: Some("xhigh"), tokens: 34_385, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let says = |program: &mut Program<AppState>, words: &str| until(program, |program| label(program, &session, CHAT.model.node()) == words);
    says(&mut program, "Opus 5.6 · Extra High");
    let claude: ChatProgram = place.programs.chat(0);
    let picks = |claude: &ChatProgram| claude.picks.lock().unwrap().clone();
    press(&mut program, &session, CHAT.model);
    until(&mut program, |program| model_list(program, &session) == rows(&[("Opus 5.6", true), ("Haiku 5.5", false), ("Gone 1", false), ("Low", false), ("High", false), ("Extra High", true)]));
    pick_model(&mut program, &session, "Low");
    assert_eq!((label(&program, &session, CHAT.model.node()), model_list(&program, &session)), ("Opus 5.6 · Low".to_string(), Vec::new()));
    until(&mut program, |_| picks(&claude) == [json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": "low" } })]);

    press(&mut program, &session, CHAT.model);
    frame(&mut program);
    pick_model(&mut program, &session, "Haiku 5.5");
    says(&mut program, "Haiku 5.5");
    until(&mut program, |_| picks(&claude).last() == Some(&json!({ "subtype": "set_model", "model": "haiku" })));
    press(&mut program, &session, CHAT.model);
    frame(&mut program);
    assert_eq!(model_list(&program, &session), rows(&[("Opus 5.6", false), ("Haiku 5.5", true), ("Gone 1", false)]), "it has no efforts");
    pick_model(&mut program, &session, "Gone 1");
    until(&mut program, |program| label(program, &session, CHAT.problem) == "Cannot change the model. It is not available.");
    says(&mut program, "Haiku 5.5");

    // At rest the list opens at once, and the pick waits for the next words.
    claude.end("");
    until(&mut program, |program| !program.app().chats[0].is_running());
    press(&mut program, &session, CHAT.model);
    frame(&mut program);
    pick_model(&mut program, &session, "Opus 5.6");
    press(&mut program, &session, CHAT.model);
    frame(&mut program);
    pick_model(&mut program, &session, "High");
    assert_eq!(label(&program, &session, CHAT.model.node()), "Opus 5.6 · High");
    assert_eq!(place.programs.chats.lock().unwrap().len(), 1, "no program starts for it");
    say(&mut program, "Work");
    let claude: ChatProgram = place.programs.chat(1);
    assert_eq!((claude.arg_after("--model").as_deref(), claude.arg_after("--effort").as_deref()), (Some("opus"), Some("high")));
}

/// A session at rest says who answered last and how full its memory was, read
/// from Claude Code's own file, with no `claude` started. The first press that
/// needs one starts it.
///
/// Red when the line of an old session is empty, or opening one starts a
/// program.
#[test]
fn a_session_at_rest_says_who_answered() {
    let place: Place = Place::new("chat_at_rest", &["main.rs"]);
    let mut answer: Value = said_elsewhere("assistant", "It fires.", "2026-12-15T09:13:08.254Z");
    (answer["effort"], answer["message"]["model"], answer["message"]["usage"]) = (json!("high"), json!("claude-opus-5-6"), json!({ "input_tokens": 2, "cache_read_input_tokens": 89_998, "output_tokens": 0 }));
    place.keep_conversation("a-1", &[said_elsewhere("user", "Make the boss fire", "2026-12-15T09:12:08.254Z"), answer]);
    let mut program: Program<AppState> = place.start_and_look();
    until(&mut program, |program| !working_on(program).is_empty());
    open_earlier(&mut program);
    tap(&mut program, &RowKey::Conversation("a-1".to_string()));
    let [session] = place.sessions().try_into().expect("one session's folder");
    let line = |program: &Program<AppState>| [CHAT.model.node(), CHAT.context_use.node(), CHAT.agents_count.node()].map(|node| label(program, &session, node));
    until(&mut program, |program| line(program) == ["Opus 5.6 · High", "Context 90K", "Agents: 0"]);
    assert!(is_there(&program, &session, CHAT.remote_control.root));
    assert!(place.programs.chats.lock().unwrap().is_empty(), "nothing started");

    // No chat ran on this PC yet: Claude Code has to say its models first.
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: Some("high"), tokens: 90_000, room: 600_000 });
    press(&mut program, &session, CHAT.model);
    until(&mut program, |program| model_list(program, &session).len() == 6);
    assert_eq!(place.programs.chat(0).arg_after("--resume").as_deref(), Some("a-1"));
    until(&mut program, |program| line(program)[1] == "Context 15%");
    program.key(Key::Escape, Mods::NONE);
    frame(&mut program);

    // At the next start its room is known, and an older `claude` says so.
    program.quitting();
    drop(program);
    *place.programs.about_claude.lock().unwrap() = None;
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| line(program) == ["Opus 5.6 · High", "Context 90K", "Agents: 0"] || line(program)[1] == "Context 15%");
}

/// "Context" opens "Compact", which has Claude sum the chat up: now, or once
/// its turn is over. The chat says what came of it, also when Claude does it
/// by itself.
///
/// Red when a chat at rest cannot be summed up, or "/compact" names it.
#[test]
fn a_chat_is_compacted() {
    let place: Place = Place::new("chat_compact", &["main.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 480_000, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    until(&mut program, |program| label(program, &session, CHAT.context_nearly_full) == "Context 80%");
    place.programs.chat(0).end("");
    until(&mut program, |program| !program.app().chats[0].is_running());

    press(&mut program, &session, CHAT.context);
    frame(&mut program);
    press(&mut program, &session, CHAT.compact);
    let claude: ChatProgram = place.programs.chat(1);
    until(&mut program, |_| claude.messages() == ["/compact"]);
    assert!(claude.asked_for_a_name.lock().unwrap().is_empty());
    claude.say(json!({ "type": "system", "subtype": "status", "status": "compacting" }));
    until(&mut program, |program| doing_words(program, &session)  == "Compacting…");
    claude.say(json!({ "type": "system", "subtype": "compact_boundary", "compact_metadata": { "trigger": "manual", "pre_tokens": 480_000, "post_tokens": 36_000 } }));
    if let Some(about) = place.programs.about_claude.lock().unwrap().as_mut() {
        about.tokens = 36_000;
    }
    claude.say(json!({ "type": "result", "subtype": "success", "is_error": false }));
    until(&mut program, |program| label(program, &session, CHAT.context_use) == "Context 6%");
    assert_eq!(pieces(&place, &session).iter().map(|piece| (piece.by, piece.text.as_str())).collect::<Vec<_>>(), [(Author::You, "/compact"), (Author::Storvald, "Compacted 480K tokens: Claude goes on from a summary of the conversation.")]);
    claude.say(json!({ "type": "system", "subtype": "status", "status": null, "compact_result": "failed", "compact_error": "Not enough messages to compact." }));
    until(&mut program, |program| talk(program, &session).ends_with("Not enough messages to compact.*"));
}

/// A screen reader is told of what Claude said, asks and why it stopped as it
/// comes, in words with no marks: once, and none of it when a chat opens.
///
/// Red when a person who does not see the chat has to look for each answer.
#[test]
fn what_claude_says_is_read_out() {
    let place: Place = Place::new("chat_read_out", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let hears = |program: &mut Program<AppState>, wanted: &str| {
        let ends: Instant = Instant::now() + Duration::from_secs(10);
        loop {
            frame(program);
            match program.take_platform_ask() {
                Some(ask) => return assert_eq!(ask, PlatformAsk::Announce { words: wanted.to_string() }),
                None => assert!(Instant::now() < ends, "nothing said {wanted:?}"),
            }
        }
    };
    say(&mut program, "Which color is it?");
    let claude: ChatProgram = place.programs.chat(0);
    until(&mut program, |_| claude.messages().len() == 1);
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "I **look** at [main.rs](main.rs)." }] } }));
    hears(&mut program, "I look at main.rs.");
    claude.say(json!({ "type": "control_request", "request_id": "1", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo test" }, "description": "Run the tests" } }));
    hears(&mut program, "Claude asks to use Bash: Run the tests");
    let choices = json!({ "questions": [{ "question": "Which one?", "options": [{ "label": "Red" }, { "label": "Blue" }], "multiSelect": false }] });
    press(&mut program, &session, CHAT.allow);
    claude.say(json!({ "type": "control_request", "request_id": "2", "request": { "subtype": "can_use_tool", "tool_name": "AskUserQuestion", "input": choices } }));
    hears(&mut program, "Claude asks: Which one? Red, Blue");
    claude.end("no more room");
    hears(&mut program, "Claude Code ended: no more room");

    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| talk(program, &session).contains("I **look** at"));
    for _ in 0..5 {
        frame(&mut again);
    }
    assert_eq!(again.take_platform_ask(), None);
}

/// The line says how many agents and commands work beside Claude's turn. The
/// turn Claude begins by itself when one is done shows as any other, and a chat
/// whose tab is closed goes on until then.
///
/// Red when such a turn has no "Stop", or a closed tab ends the agents with it.
#[test]
fn agents_in_the_background_are_counted_and_not_cut_off() {
    let place: Place = Place::new("chat_background", &["main.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 1, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    until(&mut program, |program| label(program, &session, CHAT.agents_count) == "Agents: 0");
    say(&mut program, "Look at both levels");
    let tasks = |kinds: &[(&str, &str)]| json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": kinds.iter().enumerate().map(|(at, (kind, what))| json!({ "task_id": at.to_string(), "task_type": kind, "description": what, "subagent_type": (*kind == "local_agent").then_some("general-purpose") })).collect::<Vec<_>>() });
    claude.say(tasks(&[("local_agent", "Look at level 1"), ("local_bash", "Wait"), ("local_agent", "Look at level 2")]));
    reply("Both are looked at.").into_iter().for_each(|line| claude.say(line));
    until(&mut program, |program| label(program, &session, CHAT.agents_count) == "Agents: 2 · Commands: 1");
    assert!(is_there(&program, &session, CHAT.agents_work) && !is_there(&program, &session, CHAT.agents_rest) && !is_there(&program, &session, CHAT.stop));
    assert_eq!(working_on(&program), ["  New session [busy]"]);

    // "Agents" says what each does, as it does it.
    assert!(!is_there(&program, &session, CHAT.tasks_pane));
    press(&mut program, &session, CHAT.agents);
    frame(&mut program);
    let at_work = |program: &Program<AppState>| -> Vec<(String, String)> { tasks_shown(program, &session).into_iter().map(|(what, about, _)| (what, about)).collect() };
    let words: Vec<(String, String)> = at_work(&program);
    assert_eq!(words.iter().map(|(what, _)| what.as_str()).collect::<Vec<_>>(), ["Look at level 1", "Wait", "Look at level 2"]);
    assert!(words[0].1.starts_with("general-purpose · since ") && words[1].1.starts_with("Command · since "), "{words:?}");
    claude.say(json!({ "type": "system", "subtype": "task_progress", "task_id": "2", "usage": { "tool_uses": 12 }, "last_tool_name": "Read" }));
    until(&mut program, |program| at_work(program)[2].1.ends_with(" · 12 steps, last Read"));
    press(&mut program, &session, CHAT.agents);
    frame(&mut program);
    assert!(!is_there(&program, &session, CHAT.tasks_pane));

    claude.say(json!({ "type": "system", "subtype": "init" }));
    until(&mut program, |program| is_there(program, &session, CHAT.stop));
    assert!(says_claude_thinks(&program, &session), "{:?}", doing_words(&program, &session));
    reply("One is done.").into_iter().for_each(|line| claude.say(line));
    until(&mut program, |program| !is_there(program, &session, CHAT.stop));

    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program);
    claude.say(tasks(&[]));
    frame(&mut program);
    assert!(!claude.is_let_go.load(std::sync::atomic::Ordering::Relaxed), "Claude hears of it next");
    claude.say(json!({ "type": "system", "subtype": "init" }));
    reply("All is done.").into_iter().for_each(|line| claude.say(line));
    until(&mut program, |_| claude.is_let_go.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(pieces(&place, &session).last().map(|piece| piece.text.clone()).as_deref(), Some("All is done."));
}

/// "Stop" beside an agent or a command ends that one: Claude Code is asked so by
/// its id, and the row goes once it says it is gone. When it cannot, the line
/// under the message says why.
///
/// Red when another one is stopped, when a row goes before its task does, or
/// when a task with no id (of a Storvald from before them) has the button.
#[test]
fn an_agent_in_the_background_is_stopped() {
    let place: Place = Place::new("chat_stop_agent", &["main.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 1, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Look at both levels");
    let tasks = |ids: &[&str]| json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": ids.iter().map(|id| json!({ "task_id": id, "task_type": "local_agent", "description": format!("Look at {id}") })).collect::<Vec<_>>() });
    claude.say(tasks(&["one", "two", ""]));
    reply("I look at them.").into_iter().for_each(|line| claude.say(line));
    until(&mut program, |program| label(program, &session, CHAT.agents_count) == "Agents: 3");
    press(&mut program, &session, CHAT.agents);
    frame(&mut program);
    let shown: Vec<(String, String, Option<NodeId>)> = tasks_shown(&program, &session);
    assert_eq!(shown.iter().map(|(what, _, stop)| (what.as_str(), stop.is_some())).collect::<Vec<_>>(), [("Look at one", true), ("Look at two", true), ("Look at", false)]);
    let stop: NodeId = shown[1].2.expect("it shows");
    press(&mut program, &session, stop);
    let asked = |claude: &ChatProgram| -> Vec<String> { claude.sent.lock().unwrap().iter().filter(|line| line["request"]["subtype"] == "stop_task").map(|line| line["request"]["task_id"].as_str().expect("an id").to_string()).collect() };
    until(&mut program, |_| asked(&claude) == ["two"]);
    assert_eq!(tasks_shown(&program, &session).len(), 3, "it is there until Claude Code says it is gone");
    claude.say(tasks(&["one"]));
    until(&mut program, |program| tasks_shown(program, &session).len() == 1);
    assert_eq!(label(&program, &session, CHAT.agents_count), "Agents: 1");
    // An older Claude Code knows no such request.
    claude.say(json!({ "type": "control_response", "response": { "subtype": "error", "request_id": "storvald-stop-task", "error": "Unknown request" } }));
    until(&mut program, |program| label(program, &session, CHAT.problem) == "Cannot stop the agent. Unknown request.");
}

/// The switch turns Remote Control on and off, and says when it cannot; what
/// the person says elsewhere shows in the talk.
///
/// Red when a failure leaves the switch on, or their words from the phone are
/// missing or doubled.
#[test]
fn remote_control_is_turned_on_and_off() {
    let place: Place = Place::new("chat_remote", &["main.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 1, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    until(&mut program, |program| is_there(program, &session, CHAT.remote));
    let is_on = |program: &Program<AppState>| chat_ui(program, &session).is_checked(CHAT.remote_control.root);
    let asked = |at: usize| claude.sent.lock().unwrap().get(at).map(|line| (line["request_id"].clone(), line["request"].clone()));
    assert!(!is_on(&program) && is_there(&program, &session, CHAT.remote_name));

    press(&mut program, &session, CHAT.remote_control.root);
    until(&mut program, |_| asked(0).is_some());
    let (id, request) = asked(0).expect("asked");
    assert_eq!(request, json!({ "subtype": "remote_control", "enabled": true }));
    assert_eq!((is_on(&program), label(&program, &session, CHAT.remote_state)), (true, "Connecting…".to_string()));
    claude.say(json!({ "type": "control_response", "response": { "subtype": "error", "request_id": id, "error": "You are not signed in to claude.ai." } }));
    until(&mut program, |program| !is_on(program));
    assert_eq!(label(&program, &session, CHAT.problem), "Cannot turn on Remote Control. You are not signed in to claude.ai.");

    press(&mut program, &session, CHAT.remote_control.root);
    assert_eq!(label(&program, &session, CHAT.problem), "");
    claude.say(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": id, "response": { "session_url": "https://claude.ai/code/s1" } } }));
    until(&mut program, |program| is_there(program, &session, CHAT.remote_link));
    assert!(is_on(&program) && !is_there(&program, &session, CHAT.remote_state));
    claude.say(json!({ "type": "system", "subtype": "bridge_state", "state": "failed" }));
    until(&mut program, |program| label(program, &session, CHAT.remote_state) == "Reconnecting…");

    let said_there = |words: &str| json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "text", "text": words }] } });
    say(&mut program, "From here");
    claude.say(said_there("From here"));
    claude.say(said_there("From my phone"));
    until(&mut program, |program| talk(program, &session).contains("From my phone"));
    assert_eq!(pieces(&place, &session).iter().map(|piece| (piece.by, piece.text.as_str())).collect::<Vec<_>>(), [(Author::You, "From here"), (Author::You, "From my phone")]);

    press(&mut program, &session, CHAT.remote_control.root);
    until(&mut program, |_| claude.sent.lock().unwrap().last().is_some_and(|line| line["request"] == json!({ "subtype": "remote_control", "enabled": false })));
    assert!(!is_on(&program) && is_there(&program, &session, CHAT.remote_name));
}

/// Claude Code's answer that Remote Control is on, or why it cannot be.
fn remote_answer(failed: Option<&str>) -> Value {
    let answer: Value = match failed {
        None => json!({ "subtype": "success", "request_id": "storvald-remote-on", "response": { "session_url": "https://claude.ai/code/s1" } }),
        Some(why) => json!({ "subtype": "error", "request_id": "storvald-remote-on", "error": why }),
    };
    json!({ "type": "control_response", "response": answer })
}

/// Whether `claude` was asked for Remote Control, and nothing was said to it.
fn is_asked_for_remote_alone(claude: &ChatProgram) -> bool {
    let sent = claude.sent.lock().unwrap();
    sent.iter().any(|line| line["request"] == json!({ "subtype": "remote_control", "enabled": true })) && sent.iter().all(|line| line["type"] != "user")
}

/// Whether Storvald has `claude` end.
fn is_let_go(claude: &ChatProgram) -> bool {
    claude.is_let_go.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether Remote Control goes on at the next start in the chat of `session`.
fn is_remote_kept(place: &Place, session: &str) -> bool {
    place.folder.join(chat_path(session)).with_file_name("remote-control-is-on").exists()
}

/// Storvald opened again, its window showing.
fn opened_again(place: &Place) -> Program<AppState> {
    let mut again: Program<AppState> = place.start_and_look();
    again.app_mut().bring_remote_control_back();
    again
}

/// Remote Control stays on while the chat's tab is closed, and is on again when
/// Storvald was closed and opened, until the person turns it off, here or
/// elsewhere.
///
/// Red when the phone says "disconnected" with Storvald open, when Claude begins
/// a turn nobody asked for or looks as if it works, when a chat that was
/// turned off goes on, or when a Storvald inside another one takes the chat.
#[test]
fn remote_control_stays_as_the_person_left_it() {
    let mut place: Place = Place::new("chat_remote_stays", &["main.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 1, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    until(&mut program, |program| is_there(program, &session, CHAT.remote));
    press(&mut program, &session, CHAT.remote_control.root);
    claude.say(remote_answer(None));
    until(&mut program, |program| is_there(program, &session, CHAT.remote_link));
    // Nothing was said in it yet, and it has a tab no more.
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program);
    frame(&mut program);
    assert!(page(&program).open_files().is_empty() && !is_let_go(&claude));
    assert_eq!(working_on(&program), ["  New session [idle]"]);
    drop(program);

    let has_no_chat_for_a_while = |program: &mut Program<AppState>| {
        for _ in 0..20 {
            frame(program);
            std::thread::sleep(Duration::from_millis(5));
        }
        program.app().chats.is_empty()
    };
    assert!(has_no_chat_for_a_while(&mut opened_again(&place)), "it runs live inside another Storvald");
    place.own_program = Some(Arc::new(RunningProgram));
    let mut again: Program<AppState> = place.start_and_look();
    assert!(has_no_chat_for_a_while(&mut again), "the window shows nothing yet");
    again.app_mut().bring_remote_control_back();
    until(&mut again, |_| place.programs.chats.lock().unwrap().len() == 2);
    let claude: ChatProgram = place.programs.chat(1);
    until(&mut again, |_| is_asked_for_remote_alone(&claude));
    assert_eq!(claude.arg_after("--session-id"), place.programs.chat(0).arg_after("--session-id"), "nothing to go on with yet");
    assert_eq!((working_on(&again), page(&again).open_files().len()), (vec!["  New session [idle]".to_string()], 0));
    claude.say(remote_answer(None));
    claude.say(json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "text", "text": "From my phone" }] } }));
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut again, |_| pieces(&place, &session).len() == 2);
    assert!(!is_let_go(&claude), "after a turn too");
    drop(again);

    let mut again: Program<AppState> = opened_again(&place);
    until(&mut again, |_| place.programs.chats.lock().unwrap().len() == 3);
    let claude: ChatProgram = place.programs.chat(2);
    until(&mut again, |_| is_asked_for_remote_alone(&claude));
    assert_eq!(claude.arg_after("--resume"), place.programs.chat(0).arg_after("--session-id"));
    claude.say(remote_answer(None));
    // Ended on the phone.
    claude.say(json!({ "type": "system", "subtype": "bridge_state", "state": "failed", "failure_kind": "ended_elsewhere" }));
    until(&mut again, |_| is_let_go(&claude));
    assert!(!is_remote_kept(&place, &session));

    // By the switch.
    let row: RowKey = RowKey::EarlierSession(session.clone());
    until(&mut again, |program| page(program).side_rows().iter().any(|shown| shown.key == row));
    open_earlier(&mut again);
    tap(&mut again, &row);
    until(&mut again, |program| pane_of(program, &session).is_some() && is_there(program, &session, CHAT.remote));
    press(&mut again, &session, CHAT.remote_control.root);
    let claude: ChatProgram = place.programs.chat(3);
    claude.say(remote_answer(None));
    until(&mut again, |_| is_remote_kept(&place, &session));
    press(&mut again, &session, CHAT.remote_control.root);
    assert!(!is_remote_kept(&place, &session));
}

/// Chats start one after another as Storvald opens. One that cannot connect says
/// why once it is opened, and is tried again at the next start; one whose
/// conversation another program has waits for the end of that.
///
/// Red when all of them start at once on a PC that has just opened Storvald, when
/// one failure turns Remote Control off for good, or when two programs write one
/// conversation.
#[test]
fn chats_with_remote_control_connect_one_after_another() {
    let mut place: Place = Place::new("chat_remote_two", &["main.rs"]);
    place.own_program = Some(Arc::new(RunningProgram));
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 1, room: 600_000 });
    let made = |id: &str, name: &str, stamp: &str| {
        let session = storvald::sessions::make_session(&place.folder, stamp, name, id).expect("the folder can be made");
        std::fs::write(place.folder.join(chat_path(&session.folder)), "").expect("written");
        std::fs::write(place.folder.join(chat_path(&session.folder)).with_file_name("remote-control-is-on"), "").expect("written");
        session.folder
    };
    let sessions: [String; 2] = [made("a-1", "Boss", "2026-12-20-1000"), made("b-2", "Moon", "2026-12-21-1000")];
    // The last one first. The Storvald before this one has it still.
    place.programs.set_live(&[(100, "b-2", None, "idle", &place.folder)]);
    let mut program: Program<AppState> = opened_again(&place);
    for _ in 0..60 {
        frame(&mut program);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(place.programs.chats.lock().unwrap().is_empty());
    place.programs.set_live(&[]);
    until(&mut program, |_| !place.programs.chats.lock().unwrap().is_empty());
    let first: ChatProgram = place.programs.chat(0);
    assert_eq!(first.arg_after("--session-id").as_deref(), Some("b-2"));
    for _ in 0..60 {
        frame(&mut program);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(place.programs.chats.lock().unwrap().len(), 1, "until the first one is connected");
    first.say(remote_answer(Some("No network.")));
    until(&mut program, |_| is_let_go(&first) && place.programs.chats.lock().unwrap().len() == 2);
    place.programs.chat(1).say(remote_answer(None));
    assert!(sessions.iter().all(|session| is_remote_kept(&place, session)));
    let chat = program.app_mut().chat(&place.folder, &sessions[1]);
    assert_eq!(chat.look(0).trouble, "Cannot turn on Remote Control. No network.");
}

/// A picture of one color.
fn picture(width: u32, height: u32, color: [u8; 3]) -> turbodot::Picture {
    let pixel: [u8; 4] = [color[0], color[1], color[2], 255];
    turbodot::Picture { width, height, pixels: turbodot::Buf_Straight_Srgb_4xU8_RGBA { Bytes: pixel.repeat((width * height) as usize).into_boxed_slice() } }
}

/// The pictures the chat keeps in its session's folder.
fn kept_pictures(place: &Place, session: &str) -> Vec<String> {
    let Ok(files) = std::fs::read_dir(place.folder.join(chat_path(session)).parent().expect("the session's folder").join("pictures")) else { return Vec::new() };
    let mut names: Vec<String> = files.map(|file| file.expect("a file").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// A picture pasted into the box shows above it, can be taken out again, and
/// goes with the message, before its words. The talk shows it, at the next
/// start too. A picture alone is a message, also one sent before its file is
/// written.
///
/// Red when Claude gets no picture, or one that was taken out, or the talk
/// forgets it.
#[test]
fn a_pasted_picture_goes_with_the_message() {
    let place: Place = Place::new("chat_picture", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let shown = |program: &Program<AppState>, node: NodeId| chat_ui(program, &session).source_of(node).unwrap_or_default().matches("![picture](<").count();
    let sent = |at: usize| -> Vec<Value> { claude.sent.lock().unwrap().iter().filter(|line| line["type"] == "user").nth(at).map(|line| line["message"]["content"].as_array().expect("parts").clone()).unwrap_or_default() };
    let kinds = |parts: &[Value]| parts.iter().map(|part| part["type"].as_str().expect("a kind").to_string()).collect::<Vec<_>>();
    press(&mut program, &session, CHAT.prompt);
    program.paste_picture(picture(300, 200, [200, 20, 20]));
    until(&mut program, |program| shown(program, CHAT.pasted.node()) == 1);
    let red: String = kept_pictures(&place, &session)[0].clone();
    program.paste_picture(picture(300, 200, [20, 20, 200]));
    until(&mut program, |program| shown(program, CHAT.pasted.node()) == 2);
    assert_eq!(kept_pictures(&place, &session).len(), 2);

    // "Remove" stands at the foot of its picture, or beside its word while a
    // thread reads it.
    for along in (0..60).map(|step| Epx(4.0) * step as f32) {
        let pasted: RectEpx = place_of(&program, &session, CHAT.pasted);
        tap_at(&mut program, PointEpx { x: pasted.x + along, y: pasted.y + pasted.h - Epx(7.0) });
        if kept_pictures(&place, &session).len() < 2 {
            break;
        }
    }
    let kept: Vec<String> = kept_pictures(&place, &session);
    assert!(kept.len() == 1 && kept[0] != red, "the first is gone from the disk: {kept:?}");
    frame(&mut program);
    assert_eq!(shown(&program, CHAT.pasted.node()), 1);

    say(&mut program, "Which color is it?");
    until(&mut program, |_| !sent(0).is_empty());
    let parts: Vec<Value> = sent(0);
    assert_eq!(kinds(&parts), ["image", "text"]);
    assert_eq!(parts[1]["text"], "Which color is it?");
    assert_eq!((parts[0]["source"]["type"].as_str(), parts[0]["source"]["media_type"].as_str()), (Some("base64"), Some("image/png")));
    assert!(parts[0]["source"]["data"].as_str().expect("its bytes").starts_with("iVBORw0KGgo"), "a PNG file");
    frame(&mut program);
    assert!(!is_there(&program, &session, CHAT.pasted), "it went with the message");
    assert_eq!(kept_pictures(&place, &session), kept, "and stays with the chat");
    for line in reply("Blue") {
        claude.say(line);
    }
    until(&mut program, is_at_rest);

    // Alone, and Enter at once.
    program.paste_picture(picture(20, 20, [20, 200, 20]));
    say(&mut program, "");
    until(&mut program, |_| !sent(1).is_empty());
    assert_eq!(kinds(&sent(1)), ["image"]);
    let said: String = talk(&program, &session);
    assert!(said.starts_with("> Which color is it?\n>\n> [![picture](<") && said.contains("\n\nBlue\n\n> [![picture](<"), "{said}");
    assert_eq!(pieces(&place, &session).iter().map(|piece| piece.pictures.len()).collect::<Vec<_>>(), [1, 0, 1]);
    for line in reply("Green") {
        claude.say(line);
    }
    until(&mut program, is_at_rest);

    // Pasted and not sent: over the box again at the next start, however this
    // one ended.
    program.paste_picture(picture(20, 20, [0, 0, 0]));
    until(&mut program, |program| shown(program, CHAT.pasted.node()) == 1);
    let kept: Vec<String> = kept_pictures(&place, &session);
    assert_eq!(kept.len(), 3);
    let said: String = talk(&program, &session);
    program.focus_lost();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| pane_of(program, &session).is_some() && !talk(program, &session).is_empty());
    assert_eq!((talk(&again, &session), shown(&again, CHAT.pasted.node())), (said, 1));
    assert!(is_there(&again, &session, CHAT.pasted));

    // Sent from there: it goes with the message, and does not come back.
    press(&mut again, &session, CHAT.prompt);
    say(&mut again, "And this?");
    until(&mut again, |_| pieces(&place, &session).last().is_some_and(|piece| piece.text == "And this?" && piece.pictures.len() == 1));
    again.quitting();
    drop(again);
    let mut last: Program<AppState> = place.start();
    until(&mut last, |program| talk(program, &session).contains("And this?"));
    assert_eq!((shown(&last, CHAT.pasted.node()), kept_pictures(&place, &session)), (0, kept));
}

/// While the person reads further up in a chat, a round button with an arrow
/// lies over its last lines, and a press on it goes to the end, where the
/// chat then stays as it grows. At the end there is none.
///
/// Red when a person who read back has to scroll all the way down again.
#[test]
fn an_arrow_jumps_to_the_end_of_a_chat() {
    let place: Place = Place::new("chat_jump", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Count");
    let lines = |from: u32| (from..from + 80).map(|number| format!("- {number}")).collect::<Vec<_>>().join("\n");
    for line in reply(&lines(0)) {
        claude.say(line);
    }
    until(&mut program, is_at_rest);
    let scrolled = |program: &Program<AppState>| (chat_ui(program, &session).scroll_of(CHAT.talk).y, chat_ui(program, &session).scroll_range(CHAT.talk).y);
    let settle = |program: &mut Program<AppState>| (0..5).for_each(|_| { frame(program); });
    settle(&mut program);
    assert!(scrolled(&program).1 > Epx(200.0) && !is_there(&program, &session, CHAT.to_end), "at the end");

    let talk: RectEpx = place_of(&program, &session, CHAT.talk);
    program.wheel(talk.center(), 3.0, Mods::NONE);
    settle(&mut program);
    assert!(scrolled(&program).0 < scrolled(&program).1 && is_there(&program, &session, CHAT.to_end), "{:?}", scrolled(&program));
    let arrow: RectEpx = place_of(&program, &session, CHAT.to_end);
    let picture: NodeId = chat_ui(&program, &session).page.descendants(CHAT.to_end).find(|node| chat_ui(&program, &session).page.nodes[node.index()].kind == Kind::Image).expect("the arrow's picture");
    let from_middle: PointEpx = { let (at, middle) = (place_of(&program, &session, picture).center(), arrow.center()); PointEpx { x: at.x - middle.x, y: at.y - middle.y } };
    assert!(from_middle.x.0.abs() < 0.1 && from_middle.y.0.abs() < 0.1, "in the middle of its button: {from_middle:?}");
    assert!(talk.contains(arrow.origin()) && (arrow.center().x - talk.center().x).0.abs() < 1.0 && arrow.bottom() < talk.bottom(), "{arrow:?} in {talk:?}");

    press(&mut program, &session, CHAT.to_end);
    settle(&mut program);
    assert!(!is_there(&program, &session, CHAT.to_end) && (scrolled(&program).0 - scrolled(&program).1).0.abs() < 1.0, "{:?}", scrolled(&program));
    assert_eq!(chat_ui(&program, &session).input.focused(), Some(CHAT.prompt), "the person writes on");
    say(&mut program, "On");
    for line in reply(&lines(80)) {
        claude.say(line);
    }
    until(&mut program, is_at_rest);
    settle(&mut program);
    assert!((scrolled(&program).0 - scrolled(&program).1).0.abs() < 1.0, "it follows again");
}

/// A queued message shows its pictures small beside its words, in a row as
/// high as one without. A press on one shows it large. "Edit" puts the message
/// back into the box, words and pictures, before what was typed there, and
/// Claude does not get it until it is sent again.
///
/// Red when a person cannot see which picture waits, or has to write a message
/// again to change a word of it.
#[test]
fn a_queued_message_shows_its_pictures_and_can_be_edited() {
    let place: Place = Place::new("chat_queued_picture", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let count = |program: &Program<AppState>, node: NodeId| chat_ui(program, &session).source_of(node).unwrap_or_default().matches("![picture](<").count();
    say(&mut program, "Work");
    say(&mut program, "Plain");
    program.paste_picture(picture(300, 200, [200, 20, 20]));
    until(&mut program, |program| count(program, CHAT.pasted.node()) == 1);
    say(&mut program, "Like this");
    frame(&mut program);
    assert_eq!(queued_words(&program, &session), ["Plain", "Like this"], "no words for its picture");
    let [plain, with_picture]: [chat_page::QueuedSlot; 2] = queued_rows(&program, &session).try_into().expect("two rows");
    let height = |program: &Program<AppState>, row: &chat_page::QueuedSlot| place_of(program, &session, row.root).h;
    // Read on a thread: the row is as high before and after.
    let settle = |program: &mut Program<AppState>| for _ in 0..20 { std::thread::sleep(Duration::from_millis(5)); frame(program); };
    settle(&mut program);
    assert_eq!(height(&program, &with_picture), height(&program, &plain));
    let small: RectEpx = place_of(&program, &session, with_picture.queued_pictures);
    assert!(small.w > Epx(20.0) && small.w < Epx(60.0) && !is_there(&program, &session, plain.queued_pictures), "{small:?}");

    tap_at(&mut program, small.center());
    frame(&mut program);
    assert!(is_there(&program, &session, CHAT.large), "a press shows it large");
    assert!(program.back());
    frame(&mut program);

    for letter in "and more".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    press(&mut program, &session, with_picture.edit_queued);
    frame(&mut program);
    assert_eq!((queued_words(&program, &session), typed(&program, &session).as_str(), count(&program, CHAT.pasted.node())), (vec!["Plain".to_string()], "Like this\n\nand more", 1));
    assert_eq!((kept_pictures(&place, &session).len(), chat_ui(&program, &session).input.focused()), (1, Some(CHAT.prompt)));
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut program, |_| claude.messages() == ["Work", "Plain"]);
    for line in reply("Done.") {
        claude.say(line);
    }
    until(&mut program, is_at_rest);
    program.key(Key::Enter, Mods::NONE);
    until(&mut program, |_| pieces(&place, &session).iter().any(|piece| piece.text == "Like this\n\nand more" && piece.pictures.len() == 1));
}

/// Picture files dropped on the chat, or copied and pasted into its box, go
/// with the message; a file that is no picture says so. A press on one shows it
/// large, and Esc closes that before it stops Claude.
///
/// Red when a drop on another pane lands in the chat, or a picture of the talk
/// cannot be pressed.
#[test]
fn picture_files_are_added_and_one_shows_large() {
    let place: Place = Place::new("chat_picture_files", &["main.rs", "notes.txt"]);
    let (boss, notes): (PathBuf, PathBuf) = (place.folder.join("boss.png"), place.folder.join("notes.txt"));
    picture(300, 200, [200, 20, 20]).save_png(&boss).expect("written");
    let (mut program, session) = with_chat(&place);
    let count = |program: &Program<AppState>, node: NodeId| chat_ui(program, &session).source_of(node).unwrap_or_default().matches("![picture](<").count();
    let tree: PointEpx = tree_rect(&program, TREE.lists).center();
    assert!(!program.give_files(std::slice::from_ref(&boss), Some(tree)), "the tree takes none");
    let on_talk: PointEpx = place_of(&program, &session, CHAT.talk).center();
    assert!(program.give_files(&[boss.clone(), notes], Some(on_talk)));
    until(&mut program, |program| count(program, CHAT.pasted.node()) == 1 && !label(program, &session, CHAT.problem).is_empty());
    assert_eq!(label(&program, &session, CHAT.problem), "Cannot add `notes.txt`. Use a PNG, JPEG, WebP or BMP picture.");
    assert!(program.give_files(&[boss], None), "pasted into the box, which has the keyboard");
    until(&mut program, |program| count(program, CHAT.pasted.node()) == 2);
    assert_eq!((label(&program, &session, CHAT.problem), kept_pictures(&place, &session).len()), (String::new(), 2));

    // A press at the start of the box with them is on the first.
    let press_first = |program: &mut Program<AppState>, node: NodeId, down: Epx| {
        let rect: RectEpx = place_of(program, &session, node);
        tap_at(program, PointEpx { x: rect.x + down + Epx(8.0), y: rect.bottom() - Epx(8.0) - down });
        frame(program);
    };
    press_first(&mut program, CHAT.pasted.node(), Epx::ZERO);
    assert!(is_there(&program, &session, CHAT.large) && kept_pictures(&place, &session).len() == 2);
    press(&mut program, &session, CHAT.large);
    frame(&mut program);
    assert!(!is_there(&program, &session, CHAT.large));

    say(&mut program, "Which color is it?");
    until(&mut program, |program| is_there(program, &session, CHAT.stop));
    let talk: RectEpx = place_of(&program, &session, CHAT.talk);
    for down in (0..30).map(|step| Epx(6.0) * step as f32) {
        tap_at(&mut program, PointEpx { x: talk.x + Epx(40.0), y: talk.y + Epx(10.0) + down });
        frame(&mut program);
        if is_there(&program, &session, CHAT.large) {
            break;
        }
    }
    assert!(is_there(&program, &session, CHAT.large), "one of the talk");
    assert!(program.back());
    frame(&mut program);
    assert!(!is_there(&program, &session, CHAT.large) && is_there(&program, &session, CHAT.stop), "Claude goes on");
    assert!(says_claude_thinks(&program, &session), "{:?}", doing_words(&program, &session));
}

/// A chat with a question, for a look by eye: `target/pictures/chat.png`,
/// `chat_asks.png`, `chat_new.png`, `chat_queued.png` and more.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_chat_is_drawn() {
    let place: Place = Place::new("chat_drawn", &["boss.rs", "todo-levels.md"]);
    let record: Vec<(bool, Value)> = recorded(&place.folder);
    *place.programs.recorded.lock().unwrap() = record.clone();
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: Some("xhigh"), tokens: 34_385, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let draw = |program: &mut Program<AppState>, name: &str| {
        for _ in 0..30 {
            frame(program);
        }
        gpu.draw_program(program).expect("the window is drawn").save_png(&std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
    };
    draw(&mut program, "chat_new.png");
    let messages: Vec<String> = record.iter().filter(|(is_sent, line)| *is_sent && line["type"] == "user").map(|(_, line)| line["message"]["content"][0]["text"].as_str().expect("words").to_string()).collect();
    let is_waiting = |program: &Program<AppState>| program.app().chats[0].status() == Some("asks");
    say(&mut program, &messages[0]);
    until(&mut program, is_at_rest);
    say(&mut program, &messages[1]);
    until(&mut program, is_waiting);
    press(&mut program, &session, CHAT.allow);
    until(&mut program, is_at_rest);
    draw(&mut program, "chat.png");
    // The lists of the line under the message.
    press(&mut program, &session, CHAT.model);
    until(&mut program, |program| !model_list(program, &session).is_empty());
    draw(&mut program, "chat_models.png");
    program.key(Key::Escape, Mods::NONE);
    press(&mut program, &session, CHAT.context);
    draw(&mut program, "chat_compact.png");
    program.key(Key::Escape, Mods::NONE);
    press(&mut program, &session, CHAT.agents);
    draw(&mut program, "chat_no_agents.png");
    let task = |id: &str, kind: &str, what: &str| json!({ "task_id": id, "task_type": kind, "description": what, "subagent_type": (kind == "local_agent").then_some("general-purpose") });
    place.programs.chat(0).say(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": [task("1", "local_agent", "Review the levels"), task("2", "local_bash", "Build the game")] }));
    place.programs.chat(0).say(json!({ "type": "system", "subtype": "task_progress", "task_id": "1", "usage": { "tool_uses": 12 }, "last_tool_name": "Read" }));
    draw(&mut program, "chat_agents.png");
    press(&mut program, &session, CHAT.agents);
    place.programs.chat(0).say(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": [] }));
    say(&mut program, &messages[2]);
    until(&mut program, is_waiting);
    for letter in "And then the boss".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    program.key(Key::Enter, SHIFT);
    draw(&mut program, "chat_asks.png");
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program);
    press(&mut program, &session, CHAT.allow);
    say(&mut program, "Make the ship's fire longer while it speeds up, and shorter as it lands, so a person sees how hard its engine works at any time");
    draw(&mut program, "chat_queued.png");
    drop(program);

    // Questions with choices: two at once, some picked.
    let place: Place = Place::new("chat_drawn_choices", &["boss.rs"]);
    let record: Vec<(bool, Value)> = recorded_choices(&place.folder);
    *place.programs.recorded.lock().unwrap() = record.clone();
    let (mut program, session) = with_chat(&place);
    say(&mut program, "Which color?");
    until(&mut program, is_waiting);
    draw(&mut program, "chat_choice.png");
    pick(&mut program, &session, "0/0");
    until(&mut program, is_at_rest);
    say(&mut program, "Which fruits?");
    until(&mut program, is_waiting);
    for key in ["0/0", "0/1", "1/1"] {
        pick(&mut program, &session, key);
    }
    draw(&mut program, "chat_choices.png");
    drop(program);

    // Two messages queued, one with pictures.
    let place: Place = Place::new("chat_drawn_queued", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    say(&mut program, "Make the sky darker");
    // What it does and for how long, beside the animation; its tab's ring turns.
    std::thread::sleep(Duration::from_millis(1100));
    frame(&mut program);
    draw(&mut program, "chat_thinking.png");
    let two: [PathBuf; 2] = [("red.png", picture(300, 200, [200, 60, 60])), ("green.png", picture(200, 300, [60, 160, 90]))].map(|(name, picture)| {
        picture.save_png(&place.folder.join(name)).expect("written");
        place.folder.join(name)
    });
    assert!(program.give_files(&two, None));
    say(&mut program, "And the ground like these two, with a crater where the ship lands");
    until(&mut program, |program| queued_words(program, &session).len() == 1);
    say(&mut program, "Then the boss");
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        frame(&mut program);
    }
    draw(&mut program, "chat_queued_pictures.png");
    assert!(program.back(), "Esc once");
    draw(&mut program, "chat_stop_asked.png");
    drop(program);

    // Scrolled back: the arrow to the end lies over the last lines.
    let place: Place = Place::new("chat_drawn_arrow", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    say(&mut program, "What does a level hold?");
    for line in reply(&(0..60).map(|number| format!("- Row {number} of the level: its ships, their paths, and what falls as each one goes")).collect::<Vec<_>>().join("\n")) {
        place.programs.chat(0).say(line);
    }
    until(&mut program, is_at_rest);
    draw(&mut program, "chat_at_end.png");
    let over_talk: PointEpx = place_of(&program, &session, CHAT.talk).center();
    program.wheel(over_talk, 3.0, Mods::NONE);
    draw(&mut program, "chat_scrolled_back.png");
    // While Claude works its line is under the last words, and goes with them.
    press(&mut program, &session, CHAT.to_end);
    say(&mut program, "And the boss?");
    until(&mut program, |program| says_claude_thinks(program, &session));
    draw(&mut program, "chat_line_at_end.png");
    let line: RectEpx = place_of(&program, &session, CHAT.doing_line);
    program.wheel(PointEpx { x: line.x + Epx(40.0), y: line.center().y }, 0.4, Mods::NONE);
    draw(&mut program, "chat_line_scrolled.png");
    // Commands: with a title and without, then what one wrote.
    press(&mut program, &session, CHAT.to_end);
    for (id, input) in [("t1", json!({ "command": "cp -p target/release/game.exe target/release/game-before-fix.exe && ls -la target/release && cat .cargo/config.toml", "description": "Save the old exe beside the repro, check build settings" })), ("t2", json!({ "command": "git status --short" }))] {
        place.programs.chat(0).say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": input }] } }));
        place.programs.chat(0).say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": " M a.rs\n".repeat(53) }] } }));
    }
    let wrote: String = (1..=18).map(|line| format!("test boss::fires_a_ring_{line} ... ok\n")).collect();
    place.programs.chat(0).say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "toolu_01abcdef", "name": "Bash", "input": { "command": "cargo test", "description": "Run the tests" } }] } }));
    place.programs.chat(0).say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "toolu_01abcdef", "content": wrote }] } }));
    until(&mut program, |program| talk(program, &session).contains("show 18 lines"));
    draw(&mut program, "chat_commands.png");
    press_last_link(&mut program, &session);
    draw(&mut program, "chat_unfolded.png");
    // "Copy" and "Run" over code: one line, several, a long one, and no shell's.
    answer(&mut program, &session, &place.programs.chat(0), "Push it:\n\n```sh\ngit push origin main\n```\n\nThen publish:\n\n```powershell\ncd ../wgpu   # the fork\ncargo publish -p turbodot-wgpu-core-deps-apple -p turbodot-wgpu-core-deps-emscripten -p turbodot-wgpu-core-deps-linux-android-bsd\n```\n\nIt holds:\n\n```rust\nfn main() {\n    println!(\"Hello\");\n}\n```");
    press(&mut program, &session, CHAT.to_end);
    draw(&mut program, "chat_code.png");
    let copy: RectEpx = (0..20).filter_map(|block| button_over_code(chat_ui(&program, &session), block, "Copy")).last().expect("it shows");
    tap_at(&mut program, copy.center());
    draw(&mut program, "chat_code_copied.png");
    // "Preview" under gogo code: what it draws, and a mistake with its line.
    answer(&mut program, &session, &place.programs.chat(0), "A menu:\n\n```gogo\nColumn spacing=8 {\n    Label title text=\"Moon Lander\", font_size=22\n    Button start text=\"Start\"\n    Button quit text=\"Quit\"\n}\n```\n\nAnd this does not build:\n\n```gogo\nColumn spacing=8 {\n    Label title txt=\"Moon Lander\"\n}\n```");
    for block in 0..2 {
        let preview: RectEpx = (0..20).filter_map(|block| button_over_code(chat_ui(&program, &session), block, "Preview")).next().unwrap_or_else(|| panic!("block {block} has the button"));
        tap_at(&mut program, preview.center());
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame(&mut program);
        }
    }
    draw(&mut program, "chat_gogo_code.png");
    drop(program);

    // Pictures: one in the talk, two in the message that is written.
    let place: Place = Place::new("chat_drawn_pictures", &["boss.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: Some("xhigh"), tokens: 510_000, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let paste = |program: &mut Program<AppState>, picture: turbodot::Picture, count: usize| {
        program.paste_picture(picture);
        until(program, |program| chat_ui(program, &session).source_of(CHAT.pasted).unwrap_or_default().matches("[Remove]").count() == count);
    };
    paste(&mut program, picture(800, 400, [60, 90, 160]), 1);
    say(&mut program, "Make the sky like this:");
    paste(&mut program, picture(300, 200, [200, 60, 60]), 1);
    paste(&mut program, picture(200, 300, [60, 160, 90]), 2);
    // Read on a thread, and drawn once: each picture of the window has a
    // renderer of its own here, and the first one gets them.
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        frame(&mut program);
    }
    draw(&mut program, "chat_pictures.png");
    // The keyboard on the last "Remove".
    program.key(Key::TabBack, SHIFT);
    draw(&mut program, "chat_link.png");
    // A command too long for the pane, a second after it began: its time shows.
    place.programs.chat(0).say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "cargo test ".repeat(20) } }] } }));
    // Then three: one runs, one worked, one failed.
    until(&mut program, |program| talk(program, &session).ends_with("…`"));
    std::thread::sleep(Duration::from_millis(1100));
    draw(&mut program, "chat_command.png");
    for (id, command, title) in [("t2", "git push origin main", "Push the fix"), ("t3", "cargo clippy --workspace", "Look for warnings")] {
        place.programs.chat(0).say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": command, "description": title } }] } }));
        // The one that fails took a second: its time stays there.
        std::thread::sleep(Duration::from_millis(if id == "t2" { 1100 } else { 0 }));
        place.programs.chat(0).say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": "", "is_error": id == "t2" }] } }));
    }
    until(&mut program, |program| talk(program, &session).contains("[tool_worked] Bash **Look"));
    draw(&mut program, "chat_dots.png");
}

/// Ctrl and the wheel zoom the whole chat, the box one writes in too. What
/// was said last stays in view.
#[test]
fn a_chat_zooms_whole() {
    let place: Place = Place::new("chat_zoom", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let send: RectEpx = place_of(&program, &session, CHAT.send);
    let at: PointEpx = place_of(&program, &session, CHAT.talk).center();
    program.app_mut().set_zoom_wheel_step(turbodot::WheelStep::of_percent(10)).expect("kept");
    assert!(program.wheel(at, 2.0, Mods::CTRL));
    for _ in 0..20 {
        frame(&mut program);
    }
    let level: f32 = program.app().settings.zoom.of(zoom_parts::AI_SESSIONS);
    assert!((level - 1.21).abs() < 0.001, "two notches: {level}");
    let larger: RectEpx = place_of(&program, &session, CHAT.send);
    assert!((larger.h.0 - send.h.0 * level).abs() < 0.01 && larger.w > send.w, "{larger:?} for {send:?}");
}

/// Every control of the pages has words a screen reader can say: the window's
/// own buttons, a tab's, a terminal, a chat, an open file, Home and settings.
///
/// Red when a button with a picture alone has no `accessibility_name=`: a
/// reader says "button", and nobody knows which.
#[test]
fn every_control_has_a_name() {
    use turbodot::gogo::AccessRole;
    let named = |program: &Program<AppState>, page: &str| {
        // A switch with no words before it says "On" alone.
        let nameless: Vec<AccessRole> = program.access_nodes().into_iter().filter(|(_, node)| node.name.is_empty() && matches!(node.role, AccessRole::Button | AccessRole::Check | AccessRole::Switch | AccessRole::Radio | AccessRole::Slider | AccessRole::Field | AccessRole::DropDown | AccessRole::Tab | AccessRole::MenuItem | AccessRole::TreeRow | AccessRole::PickRow | AccessRole::Drawing)).map(|(_, node)| node.role).collect();
        assert_eq!(nameless, [], "{page}\n{}", program.access_outline());
    };
    let place: Place = Place::new("access", &["main.rs", "README.md"]);
    std::fs::write(place.folder.join("look.gogo"), "View look {\n    Label text=\"Hi\"\n}\n").expect("the file can be written");
    place.begin_in_terminal();
    let mut program: Program<AppState> = place.start_and_look();
    named(&program, "a project");
    go_on_in_terminal(&place, &mut program, 0);
    named(&program, "a terminal");
    let rows: Vec<String> = program.access_nodes().into_iter().filter(|(_, node)| node.role == AccessRole::TreeRow).map(|(_, node)| node.name).collect();
    let at = |start: &str| rows.iter().position(|row| row.starts_with(start)).unwrap_or_else(|| panic!("{start}: {rows:?}"));
    assert_eq!(at("New session") + 1, at("Earlier"), "in the order they show: {rows:?}");
    start_session_by(&mut program, &RowKey::NewSession);
    named(&program, "a chat");
    for file in ["main.rs", "README.md", "look.gogo"] {
        tap(&mut program, &RowKey::File(file.to_string()));
        until(&mut program, |program| program.access_outline().contains(&format!("Pane \"{file}\"")));
        named(&program, file);
    }
    let home: PointEpx = program.ui().layout().expect("laid out").rect(home_tab(&program)).center();
    tap_at(&mut program, home);
    named(&program, "Home");
    let settings: NodeId = storvald::ui::home_page::NAMES.settings;
    let rect: RectEpx = content(&program).layout().expect("laid out").rect(settings);
    tap_at(&mut program, rect.center());
    // Settings shows in a window of its own, which has its own outline.
    let window: turbodot::WindowId = program.window_named(&storvald::settings_page::SETTINGS_WINDOW).expect("the Settings window is open");
    program.in_window(window, |program| {
        until(program, |program| program.access_outline().contains("\"Updates\""));
        named(program, "Settings");
        assert!(program.access_outline().contains("Switch \""), "{}", program.access_outline());
    });
}

/// A chat's tab shows a ring that turns while Claude is at work and a hand that
/// waves while Claude asks, in the place of Claude's icon. So does the tab of a
/// chat that is a guest in another project. A chat at rest keeps no frames
/// coming.
///
/// Red when a person cannot tell from the tabs which chat waits for them, when
/// the sign stands still, or when the window draws on with nothing that moves.
#[test]
fn a_chats_tab_says_what_claude_does() {
    let place: Place = Place::new("chat_tab_sign", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let comes_to_rest = |program: &mut Program<AppState>| (0..600).any(|_| !program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0));
    assert_eq!(sign_on_tab(&program, &session), "");
    assert!(comes_to_rest(&mut program), "a chat at rest");

    say(&mut program, "Work");
    until(&mut program, |program| says_claude_thinks(program, &session));
    frame(&mut program);
    assert_eq!(sign_on_tab(&program, &session), "busy");
    claude.say(json!({ "type": "control_request", "request_id": "r", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo run" } } }));
    until(&mut program, |program| is_there(program, &session, CHAT.allow));
    frame(&mut program);
    assert_eq!(sign_on_tab(&program, &session), "asks");
    press(&mut program, &session, CHAT.allow);
    frame(&mut program);
    frame(&mut program);
    assert_eq!(sign_on_tab(&program, &session), "busy", "answered");

    // Behind another project's tab nothing of it is drawn but the ring on its
    // project's tab.
    show_project(&mut program, &rover);
    frame(&mut program);
    assert_eq!(claude_works_by_tabs(&program), [true, false], "the chat works on, out of view");
    show_project(&mut program, &place.folder);
    frame(&mut program);
    assert_eq!(sign_on_tab(&program, &session), "busy", "in view again");

    // Its tab among Rover's: a new one there, and busy from its start.
    let pane: String = chat_path(&session);
    crate::guests::let_go_pane_over(&mut program, |ui| ui.row_for_key(PROJECT.panes, &ItemKey::from(pane.as_str())).expect("the chat's pane"), &rover);
    frame(&mut program);
    assert_eq!(sign_on_tab(&program, &session), "busy", "a guest");

    claude.say(json!({ "type": "result", "subtype": "success", "is_error": false }));
    until(&mut program, |program| program.app().chats[0].status() == Some("idle"));
    frame(&mut program);
    frame(&mut program);
    assert_eq!(sign_on_tab(&program, &session), "");
    assert!(comes_to_rest(&mut program), "at rest again");
}

/// A ring turns on the tab of the project in whose panes Claude works,
/// whichever project the chat is of, and whichever tab is picked. Two of
/// Rover's chats lie among Moon Lander's panes here, and two of Moon Lander's
/// among Rover's.
///
/// Red when the ring is on the tab of the project a chat is of, when it waits
/// until that tab is picked, or when it stays once Claude is done.
#[test]
fn a_projects_tab_says_that_claude_works_in_its_panes() {
    let place: Place = Place::new("project_tab_ring", &["main.rs"]);
    let (lander, rover): (PathBuf, PathBuf) = (place.folder.clone(), place.folder.with_file_name("Rover"));
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let mut program: Program<AppState> = place.start_and_look();
    let ends_turn = |program: &mut Program<AppState>, at: usize| {
        place.programs.chat(at).say(json!({ "type": "result", "subtype": "success", "is_error": false }));
        until(program, |program| program.app().chats[at].status() == Some("idle"));
        frame(program);
    };
    // Each with one turn behind it: "+ New session" opens the last chat again
    // while nothing was said in it.
    let new_chat_in = |program: &mut Program<AppState>, project: &Path, at: usize| -> Arc<Chat> {
        show_project(program, project);
        start_session_by(program, &RowKey::NewSession);
        until(program, |program| program.app().chats.get(at).is_some_and(|chat| chat.is_running()));
        let chat: Arc<Chat> = program.app().chats[at].clone();
        chat.say("Hi");
        ends_turn(program, at);
        chat
    };
    let [s3, s4] = [0, 1].map(|at| new_chat_in(&mut program, &lander, at));
    let [s1, s2] = [2, 3].map(|at| new_chat_in(&mut program, &rover, at));
    for chat in [&s1, &s2] {
        show_project(&mut program, &rover);
        let_go_over(&mut program, &chat_path(&chat.session), &lander);
    }
    for chat in [&s3, &s4] {
        show_project(&mut program, &lander);
        let_go_over(&mut program, &chat_path(&chat.session), &rover);
    }
    assert_eq!(claude_works_by_tabs(&program), [false, false]);
    let tab_widths = |program: &Program<AppState>| [0, 1].map(|at| program.ui().layout().expect("laid out").rect(project_tab(program, at)).w);

    for picked in [&lander, &rover] {
        show_project(&mut program, picked);
        frame(&mut program);
        let widths_at_rest: [Epx; 2] = tab_widths(&program);
        for (name, chat, at, tabs) in [("s1", &s1, 2, [true, false]), ("s2", &s2, 3, [true, false]), ("s3", &s3, 0, [false, true]), ("s4", &s4, 1, [false, true])] {
            chat.say("Work");
            frame(&mut program);
            frame(&mut program);
            assert_eq!(claude_works_by_tabs(&program), tabs, "{name} works");
            assert_eq!(tab_widths(&program), widths_at_rest, "no tab moves");
            ends_turn(&mut program, at);
            assert_eq!(claude_works_by_tabs(&program), [false, false], "{name} is done");
        }
    }

    // One in each, then the one in Moon Lander's panes ends.
    s2.say("Work");
    s3.say("Work");
    frame(&mut program);
    frame(&mut program);
    assert_eq!(claude_works_by_tabs(&program), [true, true]);
    ends_turn(&mut program, 3);
    assert_eq!(claude_works_by_tabs(&program), [false, true]);
}

/// While Claude thinks, an animation plays beside its own words. A tool in use
/// has a line in the chat and no animation, which goes on after it. Another
/// takes its place once it was shown for its time. While Claude compacts, one
/// of those for compacting plays until that is over. The line under the chat
/// says how long it has taken: a command, Claude's turn, compacting. It goes
/// with the turn. It is right under the last words of the chat, in a chat
/// longer than its pane too.
///
/// Red when no picture shows or plays while Claude thinks, when one shows
/// while a tool runs, when each tool starts another picture, when the words
/// beside a picture are another one's, when a picture stays for ever, when
/// the picture changes while Claude compacts, when a line's seconds stand or
/// a long command pushes them out of the pane, when the line of a short chat
/// is at the pane's bottom, or when a long chat pushes the line out of the
/// pane.
#[test]
fn an_animation_plays_beside_what_claude_does() {
    let place: Place = Place::new("chat_anim", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let runs_tests = |program: &Program<AppState>| talk(program, &session).rsplit('\n').next().is_some_and(|line| line.starts_with("- [tool_running] Bash `cargo test cargo test"));
    assert!(shown_anim(&program, &session).is_none() && !is_there(&program, &session, CHAT.doing_line), "Claude waits");
    say(&mut program, "Work");
    until(&mut program, |program| says_claude_thinks(program, &session));
    assert!(chat_ui(&program, &session).runtime.is_picture_moving(CHAT.claude_anim), "the picture moves");
    // Top and bottom of the chat's text, of the line on its foot, and of the
    // room the text has.
    let ends = |program: &Program<AppState>| [CHAT.talk.node(), CHAT.doing_line.node(), CHAT.talk_area.node()].map(|node| place_of(program, &session, node)).map(|rect| (rect.y.0, rect.y.0 + rect.h.0));
    let [talk, line, area] = ends(&program);
    assert!((line.1 - talk.1).abs() < 0.5 && line.0 > talk.0 + 20.0 && line.1 < area.1 - 100.0, "right under the last words, not at the pane's bottom: {talk:?} {line:?} {area:?}");

    // A tool has its own line in the chat: the one under it is as tall as with a
    // picture, and says nothing.
    let before_tool: &ClaudeAnim = shown_anim(&program, &session).expect("it shows");
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "cargo test ".repeat(20) } }] } }));
    until(&mut program, runs_tests);
    assert!(shown_anim(&program, &session).is_none() && doing_words(&program, &session).is_empty() && doing_time(&program, &session).is_empty(), "no animation, no words");
    let [_, under_tool, _] = ends(&program);
    assert!((under_tool.1 - under_tool.0 - (line.1 - line.0)).abs() < 0.5 && under_tool.0 > line.0, "the line is as tall, and under the tool's: {line:?} {under_tool:?}");
    // The animation's time stands while it is hidden: a minute of the tool
    // later it is still this turn's.
    for _ in 0..60 {
        program.frame(WINDOW_SIZE_EPX, 1.0);
    }
    claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "content": "ok" }] } }));
    until(&mut program, |program| says_claude_thinks(program, &session));
    assert_eq!(shown_anim(&program, &session), Some(before_tool), "the animation goes on after the tool");
    assert!(chat_ui(&program, &session).runtime.is_picture_moving(CHAT.claude_anim), "and moves");

    // Shown for its time, a picture gives way to another, with that one's words.
    let first: &ClaudeAnim = shown_anim(&program, &session).expect("it shows");
    let mut seconds: f32 = 0.0;
    while shown_anim(&program, &session) == Some(first) {
        assert!(seconds <= first.shown_for().0, "{first:?} still shows after {seconds} s");
        program.frame(WINDOW_SIZE_EPX, 1.0);
        seconds += 1.0;
    }
    assert!(says_claude_thinks(&program, &session), "{:?}", doing_words(&program, &session));
    assert!(chat_ui(&program, &session).runtime.is_picture_moving(CHAT.claude_anim), "the next picture moves");

    claude.say(json!({ "type": "system", "subtype": "status", "status": "compacting" }));
    until(&mut program, |program| doing_words(program, &session)  == "Compacting…");
    let compacting: &ClaudeAnim = shown_anim(&program, &session).expect("it shows");
    assert!(is_one_of(COMPACTING, compacting), "{compacting:?}");
    for _ in 0..120 {
        program.frame(WINDOW_SIZE_EPX, 1.0);
    }
    assert_eq!(shown_anim(&program, &session), Some(compacting), "the same one until Claude has compacted");
    // The line says how long Claude has compacted, by the clock.
    std::thread::sleep(Duration::from_millis(1100));
    frame(&mut program);
    assert!(doing_time(&program, &session).ends_with('s'), "{:?}", doing_time(&program, &session));
    claude.say(json!({ "type": "system", "subtype": "compact_boundary", "compact_metadata": { "trigger": "auto", "pre_tokens": 480_000, "post_tokens": 36_000 } }));
    until(&mut program, |program| says_claude_thinks(program, &session));
    // It thinks since now, not since it was asked: no time yet. Then, after the
    // animation's words, on one line with them: "Thinking 1s".
    assert_eq!(doing_time(&program, &session), "");
    std::thread::sleep(Duration::from_millis(1100));
    frame(&mut program);
    assert!(says_claude_thinks(&program, &session));
    let [words, step, time] = [CHAT.doing_beside_anim, CHAT.doing_step, CHAT.doing_beside_anim_time].map(|node| place_of(&program, &session, node));
    assert!(["1s", "2s"].contains(&doing_time(&program, &session).as_str()), "{:?}", doing_time(&program, &session));
    assert!((step.x - words.right()).0 >= 8.0 && ((time.x - step.right()).0 - 4.0).abs() < 1.0, "{words:?} {step:?} {time:?}");
    assert!(time.bottom() == step.bottom() && (step.bottom() - words.bottom()).0.abs() < 1.0, "on one line: {words:?} {step:?} {time:?}");
    claude.say(json!({ "type": "stream_event", "event": { "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": "So" } } }));
    until(&mut program, |program| says_claude_does(program, &session, "Writing"));
    assert_eq!(doing_time(&program, &session), "", "it writes since now");

    claude.say(json!({ "type": "result", "subtype": "success", "is_error": false }));
    until(&mut program, |program| !is_there(program, &session, CHAT.stop));
    assert!(shown_anim(&program, &session).is_none() && !is_there(&program, &session, CHAT.doing_line), "Claude waits again");

    // A chat longer than its pane: its text scrolls over the line.
    say(&mut program, "More");
    until(&mut program, |program| says_claude_thinks(program, &session));
    let long: String = (0..200).map(|line| format!("Line {line}\n\n")).collect();
    reply(&long).into_iter().for_each(|line| claude.say(line));
    until(&mut program, |program| !is_there(program, &session, CHAT.stop));
    let [talk, _, area] = ends(&program);
    assert!((talk.1 - area.1).abs() < 0.5, "with no line the text has all the room: {talk:?} {area:?}");
    say(&mut program, "Again");
    until(&mut program, |program| says_claude_thinks(program, &session));
    let [talk, line, area] = ends(&program);
    assert!((line.1 - talk.1).abs() < 0.5 && (line.1 - area.1).abs() < 0.5, "the line is in the pane, under the last words: {talk:?} {line:?} {area:?}");

    // A second line in the box takes of the text's room: the frame that shows
    // it shows the chat's end too.
    let scrolled = |program: &Program<AppState>| chat_ui(program, &session).scroll_of(CHAT.talk).y.0;
    let before: f32 = scrolled(&program);
    program.key(Key::Enter, SHIFT);
    frame(&mut program);
    let [shorter, line, area] = ends(&program);
    let lost: f32 = (talk.1 - talk.0) - (shorter.1 - shorter.0);
    assert!(lost > 10.0 && (line.1 - area.1).abs() < 0.5, "the box grew by a line: {talk:?} {shorter:?} {line:?} {area:?}");
    assert!((scrolled(&program) - before - lost).abs() < 2.0, "the end stays in view in that frame: {before} {} {lost}", scrolled(&program));

    // Zoomed, the text and its line still fill their room, and no more.
    assert!(program.wheel(place_of(&program, &session, CHAT.talk).center(), 30.0, Mods::CTRL), "Ctrl and the wheel zoom the chat");
    for _ in 0..30 {
        frame(&mut program);
    }
    let [talk, line, area] = ends(&program);
    let zoom: f32 = chat_ui(&program, &session).runtime.resolved().zoom_of(CHAT.talk);
    assert!(zoom > 1.1, "the chat is zoomed: {zoom}");
    assert!((line.1 - talk.1).abs() < 0.5 && (line.1 - area.1).abs() < 0.5, "zoomed: {talk:?} {line:?} {area:?}");

}

/// From its second second on, a command that runs says how long, after its
/// title, and the line under the chat says nothing. Each of two commands says
/// its own time, and keeps the one it had as it ended, in a new window too. A
/// command that the person is asked about has run since they said yes.
///
/// Red when a time stands alone under a command, when it stands still while the
/// command runs or goes on once it ended, or when it counts how long the person
/// was away.
#[test]
fn a_command_says_how_long_it_ran() {
    let place: Place = Place::new("chat_times", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let uses = |id: &str, title: &str| json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": "cargo run", "description": title } }] } });
    let used = |id: &str| json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": "" }] } });
    say(&mut program, "Check it");
    claude.say(uses("t1", "Build"));
    until(&mut program, |program| talk(program, &session).contains("**Build**"));
    std::thread::sleep(Duration::from_millis(1100));
    frame(&mut program);
    let first: Vec<String> = times(&program, &session);
    assert!(["1s", "2s"].contains(&first[0].as_str()) && doing_time(&program, &session).is_empty() && doing_words(&program, &session).is_empty(), "{first:?}");
    let whole = |program: &Program<AppState>| chat_ui(program, &session).source_of(CHAT.talk).unwrap_or_default().to_string();
    assert!(whole(&program).ends_with(&format!("- [tool_running] Bash **Build**{TIME_START}{}</span>  \n  `cargo run`", first[0])), "{}", whole(&program));
    let shown = |program: &Program<AppState>, words: &str| {
        let ui: &PageUi = chat_ui(program, &session);
        ui.draws.iter().any(|draw| matches!(draw, Draw::RichText { rich, .. } if ui.page.rich(*rich).text().starts_with(words)))
    };
    assert!(shown(&program, &format!("Bash Build {}", first[0])), "after the title, as words");

    // The second command, which the person is asked about: its time begins with
    // their yes.
    claude.say(uses("t2", "Test"));
    claude.say(json!({ "type": "control_request", "request_id": "r", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo run", "description": "Test" } } }));
    until(&mut program, |program| is_there(program, &session, CHAT.question));
    std::thread::sleep(Duration::from_millis(1100));
    frame(&mut program);
    assert_eq!(times(&program, &session).len(), 1, "the one that is asked about does not run");
    press(&mut program, &session, CHAT.allow);
    until(&mut program, |program| !is_there(program, &session, CHAT.question));
    assert_eq!(times(&program, &session).len(), 1, "it runs since now");
    std::thread::sleep(Duration::from_millis(1100));
    frame(&mut program);
    let [of_first, of_second] = times(&program, &session).try_into().expect("two times");
    assert!(seconds_in(&of_first) >= seconds_in(&first[0]) + 2 && seconds_in(&of_second) < seconds_in(&of_first) - 1, "{of_first} {of_second}");

    // The first one ends: its time stands from then on.
    claude.say(used("t1"));
    until(&mut program, |program| talk(program, &session).contains("- [tool_worked] Bash **Build**"));
    let ended: String = times(&program, &session)[0].clone();
    std::thread::sleep(Duration::from_millis(1100));
    frame(&mut program);
    let [of_first, of_second_now] = times(&program, &session).try_into().expect("two times");
    assert!(of_first == ended && seconds_in(&of_second_now) > seconds_in(&of_second), "{ended} {of_first}, {of_second} {of_second_now}");
    claude.say(used("t2"));
    until(&mut program, |program| says_claude_thinks(program, &session));
    frames(&mut program);
    let at_the_end: Vec<String> = times(&program, &session);
    assert_eq!(at_the_end.len(), 2);
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| !talk(program, &session).is_empty());
    assert_eq!(times(&again, &session), at_the_end);
}

/// `3s` as a number.
fn seconds_in(time: &str) -> u64 {
    time.strip_suffix('s').and_then(|seconds| seconds.parse().ok()).unwrap_or_else(|| panic!("less than a minute: {time}"))
}

/// What each item in `session`'s chat has for a bullet, from the first on:
/// "runs", a ring that turns; "worked", a green dot; "failed", a red one; "•".
///
/// Red here when a ring stands still.
#[track_caller]
fn bullets(program: &Program<AppState>, session: &str) -> Vec<&'static str> {
    let ui: &PageUi = chat_ui(program, session);
    let bullet_of = |item: usize| -> &'static str {
        let Some(row) = ui.runtime.bullet_row(&ui.page, CHAT.talk, item) else { return "•" };
        let shown: NodeId = ui.page.descendants(row).find(|node| *node != row).expect("the template's box");
        if ui.page.nodes[shown.index()].kind == Kind::Image {
            assert!(ui.runtime.is_picture_moving(shown), "the ring turns");
            return "runs";
        }
        let [red, green, ..]: [u8; 4] = ui.runtime.resolved().get(&ui.page, shown, prop::COLOR).expect("its color").0;
        if green > red { "worked" } else { "failed" }
    };
    (0..talk(program, session).lines().filter(|line| line.starts_with("- ")).count()).map(bullet_of).collect()
}

/// What a command wrote, opened while another command still runs, stays open as
/// that one ends, and a press closes it.
///
/// Red when it closes by itself, or when the chat's last words are cut off or
/// stand there twice.
#[test]
fn what_a_command_wrote_stays_open_as_another_ends() {
    let place: Place = Place::new("chat_open_beside", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let uses = |id: &str, command: &str| json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": command } }] } });
    let used = |id: &str, wrote: &str| json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": wrote }] } });
    say(&mut program, "Check it");
    claude.say(uses("toolu_01aaaaaa", "build"));
    claude.say(uses("toolu_01bbbbbb", "check"));
    claude.say(uses("toolu_01cccccc", "wait"));
    claude.say(used("toolu_01bbbbbb", "one\ntwo ✓"));
    until(&mut program, |program| talk(program, &session).contains("[show 2 lines]"));
    frames(&mut program);
    let folded: String = talk(&program, &session);
    press_last_link(&mut program, &session);
    frames(&mut program);
    let opened: String = talk(&program, &session);
    assert!(opened.contains("- [tool_worked] Bash `check`\n\n  ``` [Hide](<") && opened.ends_with("\n  one\n  two ✓\n  ```\n- [tool_running] Bash `wait`"), "{opened}");

    claude.say(used("toolu_01aaaaaa", ""));
    until(&mut program, |program| talk(program, &session).contains("- [tool_worked] Bash `build`"));
    assert_eq!(talk(&program, &session), opened.replace("[tool_running] Bash `build`", "[tool_worked] Bash `build`"));
    claude.say(used("toolu_01cccccc", ""));
    until(&mut program, |program| says_claude_thinks(program, &session));
    frames(&mut program);
    assert_eq!(talk(&program, &session), opened.replace("tool_running", "tool_worked"));
    press_last_link(&mut program, &session);
    frames(&mut program);
    assert_eq!(talk(&program, &session), folded.replace("tool_running", "tool_worked"), "a press closes it");
}

/// Each tool Claude uses has a line in the chat from its start on, with a ring
/// that turns where a list has its bullet. Once the tool ended, the ring is a
/// green dot, or a red one when it failed: the line stays where it is, also when
/// a tool that began before it still runs. A new window shows the dots too. One
/// that ran as its `claude` ended says that it was stopped.
///
/// Red when a command shows only once it ended, when a line goes up or down as
/// another tool ends, when a ring turns on beside a command that ended, and when
/// a failed command has a green dot.
#[test]
fn a_tool_has_a_ring_until_it_ended_then_a_dot() {
    let place: Place = Place::new("chat_dots", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let uses = |id: &str, command: &str| json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": command } }] } });
    let used = |id: &str, is_error: bool| json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": "", "is_error": is_error }] } });
    say(&mut program, "Check it");
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Both:\n\n- the build\n- the tests" }] } }));
    claude.say(uses("t1", "build"));
    claude.say(uses("t2", "test"));
    until(&mut program, |program| talk(program, &session).ends_with("- the tests\n\n- [tool_running] Bash `build`\n- [tool_running] Bash `test`"));
    frames(&mut program);
    assert_eq!(bullets(&program, &session), ["•", "•", "runs", "runs"]);
    let line = |program: &Program<AppState>, words: &str| {
        let ui: &PageUi = chat_ui(program, &session);
        ui.draws.iter().find_map(|draw| if let Draw::RichText { rect, rich, .. } = draw { (ui.page.rich(*rich).text() == words).then_some(*rect) } else { None }).unwrap_or_else(|| panic!("no {words}"))
    };
    let test: RectEpx = line(&program, "Bash test");

    claude.say(used("t2", false));
    until(&mut program, |program| talk(program, &session).ends_with("\n\n- [tool_running] Bash `build`\n- [tool_worked] Bash `test`"));
    frames(&mut program);
    assert_eq!(bullets(&program, &session), ["•", "•", "runs", "worked"]);
    assert_eq!(line(&program, "Bash test"), test, "it stays where it is");
    claude.say(used("t1", true));
    until(&mut program, |program| says_claude_thinks(program, &session));
    frames(&mut program);
    assert_eq!(bullets(&program, &session), ["•", "•", "failed", "worked"]);
    assert_eq!(line(&program, "Bash test"), test);

    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Again." }] } }));
    claude.say(uses("t3", "build"));
    until(&mut program, |program| talk(program, &session).ends_with("\n\nAgain.\n\n- [tool_running] Bash `build`"));
    claude.end("out of memory");
    until(&mut program, |program| talk(program, &session).ends_with("\n\n- [tool_failed] Bash `build`: stopped\n\n*Claude Code ended: out of memory*"));

    let outcomes: Vec<Option<ToolOutcome>> = pieces(&place, &session).iter().filter(|piece| piece.by == Author::Tool).map(|piece| piece.outcome).collect();
    assert_eq!(outcomes, [Some(ToolOutcome::Worked), Some(ToolOutcome::Failed), Some(ToolOutcome::Failed)], "as they ended");
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| !talk(program, &session).is_empty());
    frames(&mut again);
    assert_eq!(bullets(&again, &session), ["•", "•", "worked", "failed", "failed"]);
}

/// The line that says what Claude does is part of the chat: it moves up and
/// down with the last words as the person scrolls, out of view too, and is back
/// at the chat's end.
///
/// Red when the line stays at the pane's foot while the person reads further
/// up, or covers the last words at the end.
#[test]
fn what_claude_does_scrolls_with_the_chat() {
    let place: Place = Place::new("chat_line_scrolls", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Count");
    let long: String = (0..80).map(|number| format!("- {number}\n")).collect();
    reply(&long).into_iter().for_each(|line| claude.say(line));
    until(&mut program, is_at_rest);
    say(&mut program, "More");
    until(&mut program, |program| says_claude_thinks(program, &session));
    let settle = |program: &mut Program<AppState>| (0..40).for_each(|_| { program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0); });
    settle(&mut program);
    // How far the text is from its end, and the line from the text's foot.
    let back = |program: &Program<AppState>| { let ui = chat_ui(program, &session); (ui.scroll_range(CHAT.talk).y - ui.scroll_of(CHAT.talk).y).0 };
    let under = |program: &Program<AppState>| (shown_place_of(program, &session, CHAT.doing_line).bottom() - place_of(program, &session, CHAT.talk).bottom()).0;
    let line: RectEpx = place_of(&program, &session, CHAT.doing_line);
    assert!(back(&program).abs() < 1.0 && under(&program).abs() < 0.5, "{} {}", back(&program), under(&program));

    // In each frame of the way the line has moved as far as the words.
    let over_line: PointEpx = PointEpx { x: line.x + Epx(40.0), y: line.center().y };
    program.wheel(over_line, 0.2, Mods::NONE);
    for _ in 0..40 {
        program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0);
        assert!((under(&program) - back(&program).min(line.h.0)).abs() < 0.5, "the line is {} down, the words {}", under(&program), back(&program));
    }
    assert!(back(&program) > 4.0, "a turn of the wheel over the line scrolls the chat: {}", back(&program));
    program.wheel(over_line, 5.0, Mods::NONE);
    settle(&mut program);
    assert!(back(&program) > 100.0 && under(&program) >= line.h.0 - 0.5, "out of view: {} {}", back(&program), under(&program));
    press(&mut program, &session, CHAT.to_end);
    settle(&mut program);
    assert!(back(&program).abs() < 1.0 && under(&program).abs() < 0.5, "back under the last words: {} {}", back(&program), under(&program));
}

/// The picture that knocks beside what Claude asks begins with its frame: no
/// empty room at its left.
///
/// Red when the frame stands to the right of the words and the buttons under it.
#[test]
fn the_knocking_picture_has_no_room_at_its_left() {
    let svg: &str = include_str!("../assets/claude_anim/needs-you.svg");
    let number = |after: &str| -> f32 {
        let (_, rest) = svg.split_once(after).unwrap_or_else(|| panic!("no {after}"));
        rest.split(['"', ' ']).next().and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("no number after {after}"))
    };
    let frame: f32 = number("<rect x=\"") - number("stroke-width=\"") / 2.0;
    assert!((frame - number("viewBox=\"")).abs() < 0.05, "the frame's line starts at {frame}");
}

/// A command's line ends with how many lines it wrote, a link; they are in a
/// file of the session, and the chat holds none. A press on the link shows them:
/// up to 20 under the command, hidden again by a second press, and more in a
/// pane beside the chat, which the next such text takes over.
///
/// Red when a press does nothing, when what was pressed scrolls away as it
/// unfolds, when each long text opens one more tab, or when a chat holds a whole
/// build.
#[test]
fn a_press_on_the_lines_a_command_wrote_shows_them() {
    let place: Place = Place::new("chat_rest", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Build it");
    let settle = |program: &mut Program<AppState>| (0..5).for_each(|_| { frame(program); });
    let runs = |program: &mut Program<AppState>, id: &str, command: &str, count: usize| {
        let wrote: String = (1..=count).map(|line| format!("{command} {line}\n")).collect();
        claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": command } }] } }));
        claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": wrote }] } }));
        until(program, |program| talk(program, &session).contains(&format!("`{command}` [show {count} lines]")));
        settle(program);
    };
    // A chat longer than its pane, at its end.
    let long: String = (0..60).map(|number| format!("- {number}\n")).collect();
    reply(&long).into_iter().for_each(|line| claude.say(line));
    until(&mut program, is_at_rest);
    say(&mut program, "Check it");
    runs(&mut program, "toolu_01aaaaaa", "check", 18);
    let folded: String = talk(&program, &session);
    assert!(folded.ends_with(".txt>)") && !folded.contains("check 1\n"), "{folded}");

    let press_link = |program: &mut Program<AppState>| {
        press_last_link(program, &session);
        settle(program);
    };
    let scrolled = |program: &Program<AppState>| chat_ui(program, &session).scroll_of(CHAT.talk).y.0;
    let before: f32 = scrolled(&program);
    press_link(&mut program);
    let unfolded: String = talk(&program, &session);
    assert!(unfolded.contains("- [tool_worked] Bash `check`\n\n  ``` [Hide](</") && unfolded.contains("\n  check 18\n  ```"), "{unfolded}");
    assert!((scrolled(&program) - before).abs() < 1.0 && is_there(&program, &session, CHAT.to_end), "it unfolds down from where it is: {before} {}", scrolled(&program));
    press(&mut program, &session, CHAT.to_end);
    settle(&mut program);
    press_link(&mut program);
    assert_eq!(talk(&program, &session), folded, "a second press hides them");

    // Longer ones open beside the chat, the second in the first one's place.
    let said = |name: &str| -> String { format!(".storvald/sessions/{session}/said/{name}") };
    let whole = |name: &str| std::fs::read_to_string(place.folder.join(said(name))).expect("all of it is on the disk");
    press(&mut program, &session, CHAT.prompt);
    runs(&mut program, "toolu_01bbbbbb", "build", 300);
    assert!(!talk(&program, &session).contains("build 1\n") && whole("build-bbbbbb.txt").ends_with("build 300"));
    press_link(&mut program);
    let chat: String = chat_path(&session);
    assert_eq!((page(&program).open_files(), page(&program).temporary_files()), (&[chat.clone(), said("build-bbbbbb.txt")][..], &[said("build-bbbbbb.txt")][..]));
    let (left, right): (RectEpx, RectEpx) = { let ui = content(&program); let place = |path: &str| ui.layout().expect("laid out").rect(ui.row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("its pane")); (place(&chat), place(&said("build-bbbbbb.txt"))) };
    assert!(left.w > Epx(100.0) && right.x >= left.right(), "both show, side by side: {left:?} {right:?}");
    runs(&mut program, "toolu_01cccccc", "test", 40);
    press_link(&mut program);
    assert_eq!(page(&program).open_files(), [chat, said("test-cccccc.txt")], "the next one takes its place");

    // The chat closed: the other one has the room, and no empty place is left.
    press(&mut program, &session, CHAT.prompt);
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frames(&mut program);
    assert_eq!(page(&program).open_files(), [said("test-cccccc.txt")]);
    assert_eq!(rect(&program, PROJECT.none_open).h, Epx::ZERO, "\"Press a file to open it here.\" beside an open file");
    let text: RectEpx = rect(&program, content(&program).row_for_key(PROJECT.panes, &ItemKey::from(&*said("test-cccccc.txt"))).expect("its pane"));
    assert!(text.x <= left.x + Epx(1.0) && text.right() >= right.right() - Epx(1.0), "{text:?} in place of {left:?} and {right:?}");
}

/// Where the button `words` lies over the block of code `block` of what was
/// said, from 0. `None` for a block without one.
fn button_over_code(ui: &PageUi, block: usize, words: &str) -> Option<RectEpx> {
    let layout = ui.layout().expect("laid out");
    let row: RectEpx = layout.rect(ui.runtime.code_block_row(&ui.page, CHAT.talk, block)?);
    (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.text_of(*node) == Some(words)).map(|node| layout.rect(node)).find(|button| button.h > Epx::ZERO && row.contains(button.center()))
}

/// Has the chat's Claude answer `words`, and lets what was said settle.
fn answer(program: &mut Program<AppState>, session: &str, claude: &ChatProgram, words: &str) {
    say(program, "Go on");
    reply(words).into_iter().for_each(|line| claude.say(line));
    until(program, |program| talk(program, session).ends_with(words) && is_at_rest(program));
    frames(program);
}

/// Each block of code in a chat has "Copy" in its corner, which puts its text on
/// the clipboard and says so for a moment. Commands have "Run" too: it types them
/// into a terminal beside the chat, each once the one before it worked. The next
/// "Run" types into the same terminal while nothing runs there, from the
/// project's folder again.
///
/// Red when a press does nothing, when a double click runs commands twice, when
/// each press opens one more terminal, or when commands go to one in which
/// another runs, to the end of what the person began to type, or to the folder
/// the last block went to.
#[test]
fn run_over_commands_types_them_into_a_terminal_beside() {
    let place: Place = Place::new("chat_run", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    assert!(claude.arg_after("--append-system-prompt").is_some_and(|told| told.contains("\"Run\" types them into ")), "Claude knows of the button");
    answer(&mut program, &session, &claude, "Push it:\n\n```sh\n# The fork\ngit push origin main   # now\n```\n\nIt has:\n\n```rust\nfn main() {}\n```");
    let over = |program: &Program<AppState>, block: usize, words: &str| button_over_code(chat_ui(program, &session), block, words);
    assert!(over(&program, 0, "Copy").is_some() && over(&program, 1, "Copy").is_some() && over(&program, 1, "Run").is_none(), "Rust does not run in a shell");

    let one_line: RectEpx = { let ui: &PageUi = chat_ui(&program, &session); ui.layout().expect("laid out").rect(ui.runtime.code_block_row(&ui.page, CHAT.talk, 1).expect("a row")) };
    let beside: RectEpx = over(&program, 1, "Copy").expect("it shows");
    assert!((one_line.center().y - beside.center().y).0.abs() < 0.5, "in the middle of a block of one line: {beside:?} in {one_line:?}");
    let copy: RectEpx = over(&program, 0, "Copy").expect("it shows");
    tap_at(&mut program, copy.center());
    let text: Option<String> = std::iter::from_fn(|| program.take_platform_ask()).find_map(|ask| if let PlatformAsk::CopyText { text } = ask { Some(text) } else { None });
    assert_eq!(text.as_deref(), Some("# The fork\ngit push origin main   # now"), "as it was written");
    assert_eq!(over(&program, 0, "Copied"), Some(copy), "no other width: the code stays where it is");
    until(&mut program, |program| over(program, 0, "Copy") == Some(copy));

    let run: PointEpx = over(&program, 0, "Run").expect("it shows").center();
    let chat_before: RectEpx = place_of(&program, &session, CHAT.talk);
    tap_at(&mut program, run);
    let shell: ConsoleProgram = place.programs.console(0);
    until(&mut program, |_| shell.has_heard("git push origin main\r"));
    frames(&mut program);
    assert_eq!(shell.take_heard(), "git push origin main\r");
    let terminal: String = terminal_path(program.app().terminals[0].id);
    assert_eq!((page(&program).open_files(), page(&program).temporary_files().len()), (&[chat_path(&session), terminal.clone()][..], 0));
    let pane_of_terminal = |program: &Program<AppState>| rect(program, content(program).row_for_key(PROJECT.panes, &ItemKey::from(&*terminal)).expect("its pane"));
    assert!(place_of(&program, &session, CHAT.talk).w > Epx(100.0) && pane_of_terminal(&program).x >= chat_before.x + Epx(100.0), "side by side");
    program.key(Key::Char('y'), Mods::NONE);
    assert_eq!(shell.take_heard(), "y", "what the command asks is answered there");

    // The person began a line: it goes, and the commands run alone. Each press
    // is a double click.
    let run_last = |program: &mut Program<AppState>, block: usize| {
        std::thread::sleep(Duration::from_millis(510));
        let at: PointEpx = over(program, block, "Run").expect("it shows").center();
        tap_at(program, at);
        tap_at(program, at);
        frames(program);
    };
    press(&mut program, &session, CHAT.prompt);
    answer(&mut program, &session, &claude, "```powershell\ncd web\n```\n\nthen\n\n```bash\n$ ls\na.txt\n```");
    run_last(&mut program, 2);
    // Ctrl+E and Ctrl+U in `bash` and its like, Ctrl+C in PowerShell.
    let empties_line: &str = if Shell::of(&shell_in(&place.folder).program) == Shell::Unix { "\x05\x15" } else { "\x03" };
    assert_eq!(shell.take_heard(), format!("{empties_line}cd web\r"));
    run_last(&mut program, 3);
    let heard: String = shell.take_heard();
    assert!(heard.starts_with("cd ") && heard.contains("Moon Lander'") && heard.ends_with(" && ls\r"), "{heard}");
    run_last(&mut program, 3);
    assert_eq!(shell.take_heard(), "ls\r", "it is there by now");
    program.key(Key::Enter, Mods::NONE);
    shell.take_heard();
    run_last(&mut program, 3);
    assert!(shell.take_heard().starts_with("cd "), "the person may have gone elsewhere");

    // One runs there: the next one has a terminal of its own.
    place.programs.at_work.lock().unwrap().push(program.app().terminals[0].pid().expect("it runs"));
    run_last(&mut program, 3);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 2 && place.programs.console(1).has_heard("ls\r"));
    assert_eq!(shell.take_heard(), "");
}

/// gogo code in a chat has "Preview", which shows what the code draws under it, or
/// its mistake with the line, and "Hide", which takes it away. What was pressed
/// stays where it is. While Claude writes on in that code, what shows follows.
///
/// Red when a press does nothing, when the words jump to the end of the chat, or
/// when the page of half the code stays.
#[test]
fn preview_over_gogo_code_shows_what_it_draws() {
    let place: Place = Place::new("chat_preview", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let words: String = "More words.\n\n".repeat(30);
    answer(&mut program, &session, &claude, &format!("{words}```gogo\nLabel one text=\"Ready\"\n```\n\nAnd:\n\n```gogo\nLabel one txt=\"Ready\"\n```"));
    let button = |program: &Program<AppState>, block: usize, words: &str| button_over_code(chat_ui(program, &session), block, words);
    // The labels of the page of block `block`, or the mistake in its place.
    let shown = |program: &Program<AppState>, block: usize| -> String {
        let ui: &PageUi = chat_ui(program, &session);
        let preview = CHAT.talk_gogo_code.at(ui.runtime.code_block_row(&ui.page, CHAT.talk, block).expect("in view")).preview;
        let layout = ui.layout().expect("laid out");
        if layout.rect(preview.root).h == Epx::ZERO || ui.runtime.resolved().gone(&ui.page, preview.root) {
            return String::new();
        }
        if !ui.runtime.resolved().gone(&ui.page, preview.problem_room) {
            return ui.source_of(preview.problem).unwrap_or_default().to_string();
        }
        let page: &PageUi = program.child_page_ui_in(&[shown_box(program), pane_of(program, &session).expect("the chat has a pane"), preview.page]).expect("its page");
        (0..page.page.nodes.len()).map(NodeId::from_index).filter_map(|node| page.text_of(node)).filter(|words| !words.is_empty()).collect::<Vec<&str>>().join(", ")
    };
    assert_eq!((shown(&program, 0), shown(&program, 1)), (String::new(), String::new()), "nothing is drawn before a press");
    for (block, draws) in [(0, "Ready"), (1, "**Line 1, G2001:** `txt=` is not a property \u{2014} did you mean `text=`?")] {
        let at: RectEpx = button(&program, block, "Preview").expect("it shows");
        tap_at(&mut program, at.center());
        until(&mut program, |program| !shown(program, block).is_empty());
        frames(&mut program);
        assert_eq!(shown(&program, block), draws);
        assert_eq!(button(&program, block, "Hide"), Some(at), "what was pressed stays where it is");
        press(&mut program, &session, CHAT.to_end);
        frames(&mut program);
    }
    let hide: RectEpx = button(&program, 0, "Hide").expect("it shows");
    tap_at(&mut program, hide.center());
    frames(&mut program);
    assert_eq!((shown(&program, 0).as_str(), button(&program, 0, "Preview").is_some()), ("", true));

    // Claude writes code: pressed after its first line.
    say(&mut program, "Another");
    let write = |words: &str| claude.say(json!({ "type": "stream_event", "event": { "type": "content_block_delta", "delta": { "type": "text_delta", "text": words } } }));
    write("```gogo\nColumn {\n    Label one text=\"One\"\n}\n");
    until(&mut program, |program| button(program, 2, "Preview").is_some());
    let preview: RectEpx = button(&program, 2, "Preview").expect("it shows");
    tap_at(&mut program, preview.center());
    until(&mut program, |program| shown(program, 2) == "One");
    write("Label two text=\"Two\"\n");
    until(&mut program, |program| shown(program, 2).contains("Two"));
}

/// "Run" in a chat that is a guest in another project's page opens the terminal
/// there, beside the chat, and runs the commands in the chat's own project.
///
/// Red when the commands run in the other project's folder, or the terminal
/// opens where the person does not see it.
#[test]
fn run_in_a_guest_chat_runs_in_the_chats_own_project() {
    let place: Place = Place::new("chat_run_guest", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, session) = with_chat(&place);
    answer(&mut program, &session, &place.programs.chat(0), "```sh\ncargo run\n```");
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &chat_path(&session), &rover);
    let guest: String = guest_path(&place.folder, &chat_path(&session));
    let pane: NodeId = content(&program).row_for_key(PROJECT.panes, &ItemKey::from(&*guest)).expect("the guest has a pane");
    let ui: &PageUi = program.child_page_ui_in(&[shown_box(&program), PROJECT.open_files.at(pane).content]).expect("its page");
    let run: PointEpx = button_over_code(ui, 0, "Run").expect("it shows").center();
    tap_at(&mut program, run);
    let shell: ConsoleProgram = place.programs.console(0);
    until(&mut program, |_| shell.has_heard("cargo run\r"));
    assert_eq!(shell.start.folder.file_name(), place.folder.file_name());
    frames(&mut program);
    let terminal: String = guest_path(&place.folder, &terminal_path(program.app().terminals[0].id));
    assert_eq!(page(&program).open_files(), [guest, terminal]);
}

/// The animation beside what Claude does starts where the words of a command's
/// line do, and the chat has empty room under it. What Claude says, and the
/// person, start further left.
///
/// Red when the animation stands at the edge of what Claude says, or close to the
/// box to write in.
#[test]
fn claudes_line_starts_under_the_words_of_a_command() {
    let place: Place = Place::new("chat_line_place", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Check it");
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Checking." }, { "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "check" } }] } }));
    claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "content": "ok" }] } }));
    until(&mut program, |program| talk(program, &session).contains("[show 1 line]") && says_claude_thinks(program, &session));
    frames(&mut program);
    let ui: &PageUi = chat_ui(&program, &session);
    let start_of = |words: &str| ui.draws.iter().find_map(|draw| if let Draw::RichText { rect, rich, .. } = draw { ui.page.rich(*rich).text().starts_with(words).then_some(rect.x) } else { None }).unwrap_or_else(|| panic!("no {words}"));
    let (anim, talk): (RectEpx, RectEpx) = (place_of(&program, &session, CHAT.claude_anim), place_of(&program, &session, CHAT.talk));
    assert!((anim.x - start_of("Bash")).0.abs() < 1.0, "{anim:?} {:?}", start_of("Bash"));
    assert!(anim.x > start_of("Checking") + Epx(15.0), "further right than what Claude says");
    assert!(talk.bottom() - anim.bottom() >= Epx(30.0), "room under it: {anim:?} {talk:?}");
}

/// Ctrl+F in a chat shows "Find in session", over what was said: it goes to a
/// place of the words typed, and up and down from there. The places are counted
/// again as Claude goes on, and the view stays. Esc closes the bar, and the box to
/// write in has the keyboard again.
///
/// Red when Ctrl+F does nothing, when the letters land in the message, when a
/// reply that grows takes the person away from what they found, or when that Esc
/// asks whether to stop Claude.
#[test]
fn ctrl_f_finds_words_in_a_chat() {
    const CTRL: Mods = Mods { ctrl: true, ..Mods::NONE };
    let place: Place = Place::new("chat_find", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    answer(&mut program, &session, &claude, &(0..90).map(|row| format!("- Row {row}{}", if row % 30 == 3 { " has the Boss" } else { "" })).collect::<Vec<_>>().join("\n"));
    press(&mut program, &session, CHAT.prompt);
    say(&mut program, "More");
    until(&mut program, |program| says_claude_thinks(program, &session));
    program.key(Key::Char('f'), CTRL);
    frames(&mut program);
    let count = |program: &Program<AppState>| label(program, &session, CHAT.find.count.node());
    let found = |program: &Program<AppState>| chat_ui(program, &session).selected_source(CHAT.talk).unwrap_or_default().to_string();
    let scrolled = |program: &Program<AppState>| chat_ui(program, &session).scroll_of(CHAT.talk).y;
    let end: Epx = scrolled(&program);
    for letter in "boss".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frames(&mut program);
    assert_eq!((typed(&program, &session).as_str(), found(&program).as_str()), ("", "Boss"), "the field has the letters");
    assert!(count(&program).ends_with(" of 3"), "{}", count(&program));
    let press_found = |program: &mut Program<AppState>, button: NodeId| {
        press(program, &session, button);
        frames(program);
        count(program)
    };
    while count(&program) != "1 of 3" {
        press_found(&mut program, CHAT.find.back.node());
    }
    let first: Epx = scrolled(&program);
    assert!(first < end - Epx(500.0) && is_there(&program, &session, CHAT.to_end), "further up: {first:?} {end:?}");
    assert_eq!(press_found(&mut program, CHAT.find.next.node()), "2 of 3");
    assert!(scrolled(&program) > first);
    press_found(&mut program, CHAT.find.back.node());

    let before: Epx = scrolled(&program);
    claude.say(reply("And one more boss.")[0].clone());
    until(&mut program, |program| count(program).ends_with(" of 4"));
    assert_eq!((scrolled(&program), found(&program).as_str()), (before, "Boss"), "the view stays");

    assert!(program.back());
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.find.root) && !is_there(&program, &session, CHAT.stop_asked), "Esc closes the bar, and no more");
    program.key(Key::Char('x'), Mods::NONE);
    frames(&mut program);
    assert_eq!(typed(&program, &session), "x", "the box has the keyboard");
}

/// The rest of a text that opens beside its chat leaves the project's tree as
/// it was: the session's row stays picked, and no folder opens in Files. A press
/// on the file's own row in the tree picks that one, as any file's.
///
/// Red when Files opens four folders down to the text, and the sessions are out
/// of view.
#[test]
fn the_rest_of_a_text_picks_no_row_in_files() {
    let place: Place = Place::new("chat_rest_tree", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let tree = |program: &Program<AppState>| -> (Vec<ItemKey>, Vec<String>) {
        let files: Vec<String> = page(program).side_rows().iter().filter_map(|row| if let RowKey::File(path) = &row.key { Some(path.clone()) } else { None }).collect();
        (tree_ui(program).selected_keys(TREE.lists), files)
    };
    say(&mut program, "Build it");
    let wrote: String = (1..=300).map(|line| format!("build {line}\n")).collect();
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "toolu_01bbbbbb", "name": "Bash", "input": { "command": "build" } }] } }));
    claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "toolu_01bbbbbb", "content": wrote }] } }));
    until(&mut program, |program| talk(program, &session).contains("[show 300 lines]"));
    frames(&mut program);
    let before: (Vec<ItemKey>, Vec<String>) = tree(&program);
    assert_eq!(before.0, [ItemKey::from(&session_key(&program, 0))], "the session's row");
    press_last_link(&mut program, &session);
    frames(&mut program);
    let said: String = format!(".storvald/sessions/{session}/said/build-bbbbbb.txt");
    assert_eq!(page(&program).open_files(), [chat_path(&session), said.clone()]);
    // Rows come from the disk, on a thread.
    std::thread::sleep(Duration::from_millis(100));
    frames(&mut program);
    assert_eq!(tree(&program), before, "the tree as it was");

    // The folder came with the chat: the watch of the disk says so.
    program.files_changed(&[place.folder.join(".storvald")]);
    for (end, _) in said.match_indices('/') {
        let folder: RowKey = RowKey::File(said[..end].to_string());
        until(&mut program, |program| page(program).side_rows().iter().any(|row| row.key == folder));
        frames(&mut program);
        // One that is alone in its folder opens with it.
        if !tree_ui(&program).is_opened(TREE.lists, &ItemKey::from(&folder)) {
            tap(&mut program, &folder);
        }
    }
    let row: RowKey = RowKey::File(said);
    until(&mut program, |program| page(program).side_rows().iter().any(|side_row| side_row.key == row));
    frames(&mut program);
    tap(&mut program, &row);
    frames(&mut program);
    assert_eq!(tree(&program).0, [ItemKey::from(&row)], "pressed in the tree");
}

/// The rest of what a command wrote opens at the right of its chat, also in a
/// chat that is higher than wide, with the tree at its right.
///
/// Red when it opens under the chat, where both show a few lines.
#[test]
fn the_rest_of_a_text_opens_at_the_right_of_a_high_chat() {
    let place: Place = Place::new("chat_rest_right", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let chat: String = chat_path(&session);
    let pane = |program: &Program<AppState>, path: &str| -> NodeId { content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("its pane") };
    let of_chat: NodeId = pane(&program, &chat);
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_beside(PROJECT.side_pane, of_chat, turbodot::gogo::Side::Right))));
    frames(&mut program);
    drag_bar_of(&mut program, of_chat, Epx(-400.0));
    let before: RectEpx = rect(&program, of_chat);
    assert!(before.h > before.w && rect(&program, PROJECT.side_pane).x >= before.right(), "higher than wide, the tree at its right: {before:?}");

    say(&mut program, "Build it");
    let wrote: String = (1..=300).map(|line| format!("build {line}\n")).collect();
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "toolu_01bbbbbb", "name": "Bash", "input": { "command": "build" } }] } }));
    claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "toolu_01bbbbbb", "content": wrote }] } }));
    until(&mut program, |program| talk(program, &session).contains("[show 300 lines]"));
    frames(&mut program);
    press_last_link(&mut program, &session);
    frames(&mut program);

    let said: String = format!(".storvald/sessions/{session}/said/build-bbbbbb.txt");
    assert_eq!(page(&program).open_files(), [chat.clone(), said.clone()]);
    let (chat, rest, tree): (RectEpx, RectEpx, RectEpx) = (rect(&program, of_chat), rect(&program, pane(&program, &said)), rect(&program, PROJECT.side_pane));
    assert!(rest.x >= chat.right() && tree.x >= rest.right(), "the chat, the rest of the text, the tree: {chat:?} {rest:?} {tree:?}");
    assert!(chat.h == before.h && rest.h == before.h, "each as high as the chat was");
}

/// While Claude asks something, an animation knocks beside its title, again
/// and again until the person answers.
///
/// Red when no picture shows beside what Claude asks, when it stands still,
/// or when it stays after the answer.
#[test]
fn an_animation_knocks_beside_what_claude_asks() {
    let place: Place = Place::new("chat_needs_you", &["main.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let knocks = |program: &Program<AppState>| is_there(program, &session, CHAT.needs_you) && chat_ui(program, &session).runtime.is_picture_moving(CHAT.needs_you);
    assert!(!is_there(&program, &session, CHAT.needs_you), "Claude asks nothing");
    say(&mut program, "Work");
    until(&mut program, |program| says_claude_thinks(program, &session));
    claude.say(json!({ "type": "control_request", "request_id": "r", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo run" } } }));
    until(&mut program, |program| is_there(program, &session, CHAT.allow));
    frame(&mut program);
    assert!(knocks(&program) && shown_anim(&program, &session).is_none(), "the picture for work gives way to the knock");
    // Its SVG plays once, in a second and a half: after a minute it still moves.
    for _ in 0..60 {
        program.frame(WINDOW_SIZE_EPX, 1.0);
    }
    assert!(knocks(&program), "it knocks until the answer");
    press(&mut program, &session, CHAT.allow);
    until(&mut program, |program| says_claude_thinks(program, &session));
    assert!(!is_there(&program, &session, CHAT.needs_you), "answered");
}

/// Where the page is that shows the chat in the pane with the path `path`,
/// of the project whose tab shows. `None`: no pane has that path, or its
/// pane shows no page.
fn chat_page_at(program: &mut Program<AppState>, path: &str) -> Option<*const ChatPage> {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path))?;
    let mut at: Option<*const ChatPage> = None;
    program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
        host.with_child_page(PROJECT.open_files.at(pane).content, |page: &mut ChatPage, _| at = Some(std::ptr::from_ref(page)));
    });
    at
}

/// A chat of one project, let go in its pane's window over the panes of
/// another project, shows there as a guest: with the page that showed it,
/// and a tab that names its own project. A link in it opens its own
/// project's file there. Its row stays in its own project's tree, where a
/// press shows it in the other project with the keyboard, and Claude answers
/// there. Its tab closed there stops no work, and a press on its row then
/// opens it in its own project.
///
/// Red when a person cannot put a chat of one project beside the files of
/// another: the window let go over them stays a window of its own. Red too
/// when a link in such a chat leads nowhere.
#[test]
fn a_chat_let_go_over_another_projects_panes_is_a_guest_there() {
    let place: Place = Place::new("chat_guest", &["main.rs"]);
    std::fs::write(place.folder.join("main.rs"), "one\ntwo\nthree\n").expect("the file can be written");
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Work");
    until(&mut program, |_| !claude.asked_for_a_name.lock().unwrap().is_empty());
    let asked: Value = claude.asked_for_a_name.lock().unwrap()[0].clone();
    claude.say(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": asked["request_id"], "response": { "title": "Boss fight" } } }));
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t", "name": "Edit", "input": { "file_path": place.folder.join("main.rs").display().to_string() } }] } }));
    claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "content": "ok" }] }, "tool_use_result": { "structuredPatch": [{ "oldStart": 3, "oldLines": 1, "newStart": 3, "newLines": 1, "lines": ["-3", "+three"] }] } }));
    claude.say(json!({ "type": "result", "subtype": "success", "is_error": false }));
    until(&mut program, |program| working_on(program) == ["  Boss fight [idle]"]);
    let home: String = chat_path(&session);
    let before: *const ChatPage = chat_page_at(&mut program, &home).expect("the chat has its page");
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &home, &rover);

    let guest: String = guest_path(&place.folder, &home);
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&guest), "a guest in Rover");
    assert_eq!(chat_page_at(&mut program, &guest), Some(before), "with the page that showed it in Moon Lander");
    assert_eq!(tab_titles(&program), ["Boss fight"]);
    let ui: &PageUi = content(&program);
    assert!((0..ui.page.nodes.len()).map(NodeId::from_index).any(|node| ui.text_of(node) == Some("Moon Lander") && rect(&program, node).w > Epx::ZERO), "its tab names its project");
    // The page of the guest's pane, in Rover.
    fn guest_ui<'a>(program: &'a Program<AppState>, guest: &str) -> &'a PageUi {
        let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(guest)).expect("the guest has a pane");
        program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content]).expect("its page")
    }

    // "Edit main.rs:3", a line of a list: somewhere down the talk's left.
    let talk: RectEpx = guest_ui(&program, &guest).layout().expect("laid out").rect(CHAT.talk);
    for down in (0..40).map(|step| Epx(6.0) * step as f32) {
        tap_at(&mut program, PointEpx { x: talk.x + Epx(90.0), y: talk.y + down });
        if page(&program).open_files().len() == 2 {
            break;
        }
    }
    let file: String = guest_path(&place.folder, "main.rs");
    assert_eq!(page(&program).open_files(), [guest.clone(), file.clone()], "the link opens Moon Lander's file, a guest too");

    // Its row is in Moon Lander's tree. A press there shows it in Rover.
    show_project(&mut program, &place.folder);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "no pane of it in Moon Lander");
    let row: RowKey = session_key(&program, 0);
    tap(&mut program, &row);
    until(&mut program, |program| program.child_page::<ProjectPage>(shown_box(program)).is_some_and(|page| page.folder() == rover));
    frames(&mut program);
    say(&mut program, "More");
    for line in reply("Yes.") {
        claude.say(line);
    }
    until(&mut program, |program| guest_ui(program, &guest).source_of(CHAT.talk).is_some_and(|talk| talk.ends_with("> More\n\nYes.")));

    // Its tab closed in Rover: Claude's program is let go of, as at home.
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frame(&mut program);
    frame(&mut program);
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&file), "the chat's tab is closed");
    until(&mut program, |_| claude.is_let_go.load(std::sync::atomic::Ordering::Relaxed));
    show_project(&mut program, &place.folder);
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Boss fight"]);
    open_earlier(&mut program);
    tap(&mut program, &RowKey::EarlierSession(session.clone()));
    until(&mut program, |program| page(program).open_files() == [home.clone()]);
}

/// "+ New session" shows the chat in which nothing was said where that chat
/// is a guest, in another project's panes, and starts no second session.
///
/// Red when a person with an unused chat in another project's panes gets
/// one more session at each press.
#[test]
fn a_new_session_shows_the_unused_chat_that_is_a_guest() {
    let place: Place = Place::new("chat_guest_unused", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, session) = with_chat(&place);
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &chat_path(&session), &rover);
    let guest: String = guest_path(&place.folder, &chat_path(&session));
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&guest), "a guest in Rover");

    show_project(&mut program, &place.folder);
    start_session_by(&mut program, &RowKey::NewSession);
    until(&mut program, |program| program.child_page::<ProjectPage>(shown_box(program)).is_some_and(|page| page.folder() == rover));
    assert_eq!(place.sessions(), [session], "no second session");
    assert_eq!(content(&program).picked_tab(PROJECT.panes), Some(storvald::ui::project_page::Pane::File(ItemKey::Str(guest))));
}
