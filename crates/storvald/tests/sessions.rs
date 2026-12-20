//! The sessions of Claude Code in a project's side pane, run with no window
//! and no `claude` (`place`).

mod place;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use place::*;
use serde_json::json;
use storvald::AppState;
use storvald::session_watch::SessionWatch;
use storvald::sessions::chat_path;
use storvald::side_rows::{List, RowKey};
use turbodot::Program;
use turbodot::prelude::ItemKey;
use turbodot::gogo::{Kind, PointEpx, RectEpx, SizeEpx, TextMeasure};
use turbodot::prelude::{Epx, PageUi, PxPerEpx};

/// A session is started under the name typed, in a folder of its own, with
/// Storvald's rules, skills and notes; its row says that it starts, then what
/// it does, then sits in "Earlier", where a press goes on with it.
///
/// Red when Enter starts nothing, the session's row comes twice or jumps to
/// "Earlier" while it starts, or going on starts a new conversation.
#[test]
fn a_session_is_started_followed_and_gone_on_with() {
    let place: Place = Place::new("started", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    assert_eq!(side_pane(&program), ["Working on", "  + New session", "  + New session in a terminal", "  Earlier", "    No earlier sessions yet", "Terminals", "  + New terminal"]);

    tap(&mut program, &RowKey::NewSessionInTerminal);
    assert!(is_shown(&program, PROJECT.new_session));
    assert!(program.back(), "Esc closes the box");
    frame(&mut program);
    assert!(!is_shown(&program, PROJECT.new_session) && place.programs.started.lock().unwrap().is_empty() && page(&program).open_files().is_empty());

    start_session(&mut program, "Boss fight");
    let id: String = place.programs.arg_after(0, "--session-id").expect("a new conversation");
    assert_eq!(place.programs.arg_after(0, "--name").as_deref(), Some("Boss fight"));
    assert_eq!(place.programs.console(0).start.folder.file_name(), place.folder.file_name(), "in the project's folder");
    let [folder] = place.sessions().try_into().expect("one session's folder");
    assert!(folder.ends_with("-boss-fight"), "{folder}");
    let settings: PathBuf = PathBuf::from(place.programs.arg_after(0, "--settings").expect("settings of its own"));
    assert!(std::fs::read_to_string(&settings).expect("the file is there").contains("session-notes"));
    assert!(place.claude.join("rules/storvald/treat-repos-as-public.md").is_file(), "Storvald's rules");
    assert!(PathBuf::from(place.programs.arg_after(0, "--plugin-dir").expect("Storvald's skills")).join("skills/doc/SKILL.md").is_file());

    assert_eq!(working_on(&program), ["  Boss fight [starting]"]);
    let row: RowKey = session_key(&program, 0);
    place.programs.set_live(&[(100, &id, Some("Boss fight"), "busy", &place.folder)]);
    until(&mut program, |program| working_on(program) == ["  Boss fight [busy]"]);
    assert_eq!(session_key(&program, 0), row, "the same row");
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    assert_eq!(shown_terminal(&program), None, "a file has its place");
    tap(&mut program, &row);
    assert_eq!(shown_terminal(&program), Some(0), "its pane is picked again");
    assert_eq!(place.programs.started.lock().unwrap().len(), 1);

    // Its program ends: Claude Code may list it for a moment more.
    place.keep_conversation(&id, &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    place.programs.console(0).end("");
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Boss fight"]);
    assert_eq!(page(&program).open_files(), ["main.rs"], "its pane goes");
    place.programs.set_live(&[]);
    open_earlier(&mut program);
    tap(&mut program, &RowKey::EarlierSession(folder.clone()));
    assert_eq!(place.programs.arg_after(1, "--resume"), Some(id));
    assert_eq!(place.programs.arg_after(1, "--session-id"), None);
    until(&mut program, |program| working_on(program) == ["  Boss fight [starting]"]);
    assert_eq!(place.sessions(), [folder], "the same session");
}

/// Claude Code's name for a session with none typed is kept, and so is the
/// new conversation of one that was begun anew (`/clear`): the next start of
/// Storvald shows both, and goes on with the last.
#[test]
fn what_claude_code_says_of_a_session_is_kept() {
    let place: Place = Place::new("kept", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    start_session(&mut program, "");
    assert_eq!(place.programs.arg_after(0, "--name"), None, "Claude names it");
    let id: String = place.programs.arg_after(0, "--session-id").expect("a new conversation");
    place.programs.set_live(&[(100, &id, None, "idle", &place.folder)]);
    until(&mut program, |program| working_on(program).first().is_some_and(|row| row.ends_with("[idle]")));
    place.programs.set_live(&[(100, "after-clear", Some("Fix the menu"), "idle", &place.folder)]);
    until(&mut program, |program| working_on(program) == ["  Fix the menu [idle]"]);
    place.keep_conversation("after-clear", &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    place.programs.console(0).end("");
    place.programs.set_live(&[]);
    // A terminal that still runs at the close comes back at the next start.
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Fix the menu"]);
    program.quitting();

    let mut again: Program<AppState> = place.start();
    assert_eq!(working_on(&again), ["  Earlier", "    Fix the menu"], "before Claude Code is asked");
    open_earlier(&mut again);
    tap(&mut again, &RowKey::EarlierSession(place.sessions()[0].clone()));
    assert_eq!(place.programs.arg_after(1, "--resume").as_deref(), Some("after-clear"));
}

/// "Working on" shows what the last look at the sessions found from the first
/// frame of the next start, before Claude Code answers; its answer then
/// replaces it.
///
/// Red when a session held elsewhere shows only once Claude Code answers, some
/// 200 ms after the window.
#[test]
fn the_last_look_shows_at_the_next_start_before_claude_code_answers() {
    let mut place: Place = Place::new("last_look", &["main.rs"]);
    place.programs.set_live(&[(7, "live", Some("In a terminal"), "idle", &place.folder)]);
    place.keep_conversation("talk", &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    let mut program: Program<AppState> = place.start_and_look();
    until(&mut program, |program| working_on(program).len() == 3);
    let seen: Vec<String> = working_on(&program);
    assert!(seen[0] == "  In a terminal [idle]" && seen[1] == "  Earlier", "{seen:?}");
    program.quitting();

    let answers: Arc<StandIn> = std::mem::replace(&mut place.programs, Arc::new(StandIn::default()));
    assert_eq!(working_on(&place.start()), seen, "Claude Code never answers at this start");

    place.programs = answers;
    place.programs.set_live(&[]);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| !working_on(program).contains(&seen[0]));
}

/// A terminal closed before anything was said leaves no row and no folder.
/// One whose conversation Claude Code deleted starts a new one under its name.
/// "Earlier" shows from the start, open, and says why it holds nothing; the
/// first session that ends shows in it.
///
/// Red when a press on a row in "Earlier" shows "No conversation found".
#[test]
fn a_session_with_nothing_to_go_on_with_starts_anew_or_goes() {
    let place: Place = Place::new("unused", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    let is_earlier_open = |program: &Program<AppState>| content(program).is_opened(PROJECT.lists, &ItemKey::from(&RowKey::earlier()));
    let rows: Vec<String> = side_pane(&program);
    assert!(rows.windows(2).any(|rows| rows == ["  Earlier", "    No earlier sessions yet"]) && is_earlier_open(&program), "{rows:#?}");
    start_session(&mut program, "Opened and closed");
    place.programs.console(0).end("");
    until(&mut program, |program| working_on(program).is_empty());
    assert!(place.sessions().is_empty());

    start_session(&mut program, "Boss fight");
    let id: String = place.programs.arg_after(1, "--session-id").expect("a new conversation");
    let [folder] = place.sessions().try_into().expect("one session's folder");
    std::fs::write(place.folder.join(".storvald/sessions").join(&folder).join("notes-ai.md"), "The boss has three arms.").expect("Claude wrote a note");
    place.programs.console(1).end("");
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Boss fight"]);
    assert!(is_earlier_open(&program));
    tap(&mut program, &RowKey::EarlierSession(folder));
    assert_eq!((place.programs.arg_after(2, "--session-id"), place.programs.arg_after(2, "--resume")), (Some(id), None));
    assert_eq!(place.programs.arg_after(2, "--name").as_deref(), Some("Boss fight"));
}

/// Sessions started elsewhere are listed when they work in the project or in
/// a folder under it. One whose window is not found says so.
#[test]
fn sessions_started_elsewhere_are_listed() {
    let place: Place = Place::new("elsewhere", &["main.rs"]);
    let under: PathBuf = place.folder.join("web");
    let other: PathBuf = place.folder.parent().expect("a folder").join("another game");
    place.programs.set_live(&[(7, "a", Some("In an editor"), "busy", &place.folder), (8, "b", Some("Deep"), "idle", &under), (9, "c", Some("Another's"), "idle", &other)]);
    let mut program: Program<AppState> = place.start_and_look();
    assert_eq!(working_on(&program), ["  In an editor [busy]", "  Deep [idle]"]);
    tap(&mut program, &RowKey::Session("a".to_string()));
    let says = |program: &Program<AppState>| content(program).text_of(PROJECT.notice).unwrap_or_default().to_string();
    assert!(says(&program).contains("In an editor") && is_shown(&program, PROJECT.notice), "{}", says(&program));
    tap(&mut program, &RowKey::List(List::Todos));
    assert!(!is_shown(&program, PROJECT.notice), "gone with the next press");
}

/// A session of VS Code says where it runs, and a press shows VS Code. When it
/// has ended it is in "Earlier", and a press there opens it as a chat.
#[test]
fn a_session_of_another_editor_stays_when_it_ends() {
    let place: Place = Place::new("vs_code", &["main.rs"]);
    place.programs.in_vs_code.lock().unwrap().push(7);
    place.programs.with_window.lock().unwrap().push(7);
    let lines = [said_elsewhere("user", "Make the boss fire", "2026-12-15T09:12:08.254Z"), said_elsewhere("assistant", "It fires.", "2026-12-15T09:13:08.254Z"), json!({ "type": "ai-title", "aiTitle": "Boss fight" })];
    place.keep_conversation("a", &lines);
    place.keep_conversation("by-a-script", &[json!({ "type": "user", "entrypoint": "sdk-cli", "message": { "content": "hi" } })]);
    place.programs.set_live(&[(7, "a", Some("Boss fight"), "idle", &place.folder)]);
    let mut program: Program<AppState> = place.start_and_look();
    assert_eq!(working_on(&program), ["  Boss fight [VS Code, idle]"]);
    tap(&mut program, &RowKey::Session("a".to_string()));
    assert_eq!(*place.programs.shown.lock().unwrap(), [7]);
    assert!(page(&program).open_files().is_empty() && !is_shown(&program, PROJECT.notice), "nothing opens here");

    place.programs.set_live(&[]);
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Boss fight"]);
    open_earlier(&mut program);
    tap(&mut program, &RowKey::Conversation("a".to_string()));
    let [folder] = place.sessions().try_into().expect("it is a session here now");
    assert!(folder.ends_with("-boss-fight"), "{folder}");
    assert_eq!(page(&program).open_files(), [chat_path(&folder)]);
    assert_eq!(working_on(&program), ["  Earlier", "    Boss fight"], "once");
    let picked: Vec<RowKey> = content(&program).selected_keys(PROJECT.lists).iter().filter_map(RowKey::of).collect();
    assert_eq!(picked, [RowKey::Conversation("a".to_string())], "its row is picked, the one it had");
    assert!(place.programs.chats.lock().unwrap().is_empty(), "no `claude` starts for a look");

    // VS Code has it open again: its window shows, not the chat here.
    place.programs.set_live(&[(7, "a", Some("Boss fight"), "busy", &place.folder)]);
    until(&mut program, |program| working_on(program) == ["  Boss fight [VS Code, busy]"]);
    tap(&mut program, &RowKey::Session("a".to_string()));
    assert_eq!(*place.programs.shown.lock().unwrap(), [7, 7]);
}

/// One press on a folder opens the ones that lie alone in each other, down to
/// the first with a file or with two folders in it; so does one on a group of
/// "Skills & rules".
#[test]
fn folders_alone_in_each_other_open_together() {
    let place: Place = Place::new("alone", &["main.rs"]);
    for folder in ["java/com/moon/lander", "java/com/moon/rocket", "web/css", "web/js"] {
        std::fs::create_dir_all(place.folder.join(folder)).expect("the folder can be made");
    }
    let facts: PathBuf = place.folder.join(".claude/memory/ai/public");
    std::fs::create_dir_all(&facts).expect("the folder can be made");
    std::fs::write(facts.join("fact.md"), "One").expect("the file can be written");
    let mut program: Program<AppState> = place.start_and_look();
    let opened = |program: &Program<AppState>| -> Vec<String> {
        let mut keys: Vec<String> = content(program).opened_keys(PROJECT.lists).iter().filter_map(RowKey::of).filter(|key| *key != RowKey::earlier()).map(|key| key.text()).filter(|key| key.contains('/')).collect();
        keys.sort();
        keys
    };
    tap(&mut program, &RowKey::File("web".to_string()));
    assert_eq!(opened(&program), ["files/web"], "two folders in it");
    tap(&mut program, &RowKey::File("java".to_string()));
    assert_eq!(opened(&program), ["files/java", "files/java/com", "files/java/com/moon", "files/web"]);
    assert!(page(&program).rows().iter().any(|row| row.path == "java/com/moon/lander"), "and shows what is in the last");

    tap(&mut program, &RowKey::List(List::Files));
    tap(&mut program, &RowKey::List(List::SkillsAndRules));
    let of_rules = |program: &Program<AppState>| -> Vec<String> { opened(program).into_iter().filter(|key| key.starts_with("group/")).collect() };
    assert!(of_rules(&program).is_empty(), "\u{201C}Project\u{201D} and \u{201C}System\u{201D} in it");
    tap(&mut program, &RowKey::Group("project".to_string()));
    assert_eq!(of_rules(&program), ["group/project", "group/project/memory", "group/project/memory/ai/public"]);
}

/// A project opened the first time gets its `.gitignore` line, and is asked
/// once where Claude's memory goes; the answer holds at the next start. One
/// with nothing in it yet keeps the memory inside with no question.
#[test]
fn a_project_is_set_up_for_claude_code_once() {
    let settings = |place: &Place| std::fs::read_to_string(place.folder.join(".claude/settings.local.json")).unwrap_or_default();
    let ignored = |place: &Place| std::fs::read_to_string(place.folder.join(".gitignore")).unwrap_or_default();

    let place: Place = Place::new("asked_yes", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    assert!(ignored(&place).contains(".claude/settings.local.json"));
    assert!(is_shown(&program, PROJECT.memory_question));
    let at: PointEpx = rect(&program, PROJECT.memory_yes).center();
    tap_at(&mut program, at);
    assert!(!is_shown(&program, PROJECT.memory_question));
    assert!(settings(&place).contains("autoMemoryDirectory") && ignored(&place).contains(".claude/memory/ai/private/"));
    program.quitting();
    std::fs::write(place.folder.join(".gitignore"), "").expect("the person took the lines out");
    let program: Program<AppState> = place.start_and_look();
    assert!(!is_shown(&program, PROJECT.memory_question));
    assert_eq!(ignored(&place), "", "once ever");

    let place: Place = Place::new("asked_no", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    let at: PointEpx = rect(&program, PROJECT.memory_no).center();
    tap_at(&mut program, at);
    assert!(!is_shown(&program, PROJECT.memory_question));
    program.quitting();
    let mut program: Program<AppState> = place.start_and_look();
    for _ in 0..5 {
        frame(&mut program);
    }
    assert!(!is_shown(&program, PROJECT.memory_question), "answered");
    assert_eq!(settings(&place), "");

    let place: Place = Place::new("new", &[]);
    let program: Program<AppState> = place.start_and_look();
    assert!(!is_shown(&program, PROJECT.memory_question));
    assert!(settings(&place).contains("autoMemoryDirectory"));
}

/// With no `claude` on the PC nothing is written into the project, and "+
/// New session" says what is missing.
#[test]
fn without_claude_code_a_press_says_what_is_missing() {
    let mut place: Place = Place::new("none", &["main.rs"]);
    place.programs = Arc::new(StandIn::default());
    let mut program: Program<AppState> = place.start();
    for row in [RowKey::NewSession, RowKey::NewSessionInTerminal] {
        start_session_by(&mut program, &row, "boss");
        assert!(content(&program).text_of(PROJECT.notice).is_some_and(|words| words.contains("not installed")));
    }
    assert!(page(&program).open_files().is_empty() && working_on(&program).is_empty() && place.sessions().is_empty() && !place.folder.join(".gitignore").exists());
}

/// The window is woken for a list that changed, not for one that is the
/// same: a page at rest draws no frame.
#[test]
fn a_change_wakes_the_window() {
    let folder: PathBuf = std::env::temp_dir().join("storvald_watched");
    let programs: Arc<StandIn> = Arc::new(StandIn { has_claude: true, ..StandIn::default() });
    programs.set_live(&[(1, "a", None, "busy", &folder)]);
    let (woken, wakes) = std::sync::mpsc::channel();
    let watch: SessionWatch = SessionWatch::start(programs.clone(), folder.clone(), None, Some(Arc::new(move || woken.send(()).expect("the test waits"))));
    let wait = |seconds: u64| wakes.recv_timeout(std::time::Duration::from_secs(seconds));
    assert!(wait(20).is_ok(), "the first list");
    assert_eq!(watch.take().map(|look| look.live.len()), Some(1));
    assert!(wait(3).is_err() && watch.take().is_none(), "looked again, and nothing new");
    programs.set_live(&[(1, "a", None, "idle", &folder)]);
    assert!(wait(20).is_ok());
    assert_eq!(watch.take().expect("a new list").live[0].status, "idle");
}

/// The box for a new session's name shows right under the row that was
/// pressed, over it where the window ends too soon, and always with all of
/// it in view: also when the window gets smaller while the box shows.
///
/// Red when the box lies on the words of its row, far from them, or over the
/// window's edge.
#[test]
fn the_box_for_a_name_shows_beside_its_row() {
    let place: Place = Place::new("beside", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    for key in [RowKey::NewSession, RowKey::NewSessionInTerminal] {
        tap(&mut program, &key);
        let places = |program: &mut Program<AppState>, window: SizeEpx| {
            program.frame(window, 1.0 / 60.0);
            program.frame(window, 1.0 / 60.0);
            let page: RectEpx = rect(program, PROJECT.project_page);
            let (row, name): (RectEpx, RectEpx) = (row_rect(program, &key), rect(program, PROJECT.new_session));
            assert!(name.x >= page.x + Epx(8.0) && name.right() + Epx(8.0) <= page.right() && name.y >= page.y + Epx(8.0) && name.bottom() + Epx(8.0) <= page.bottom(), "{name:?} in {page:?}");
            (row, name)
        };
        let (row, name) = places(&mut program, storvald::WINDOW_SIZE_EPX);
        assert_eq!(name.y, row.bottom() + Epx(4.0), "{key:?}");
        assert!(name.x > row.x && name.x < row.x + Epx(30.0), "{name:?} starts where the row's words do");
        // Too narrow for the box to start where the row's words do, too.
        let (row, name) = places(&mut program, SizeEpx::new(345.0, row.bottom().0 + 20.0));
        assert_eq!(name.bottom() + Epx(4.0), row.y, "{key:?}, no room under it");
        program.back();
        assert!({ frame(&mut program); !is_shown(&program, PROJECT.new_session) });
    }
}

/// The words in one line of a row stand on one row of pixels, however the
/// screen is scaled, small ones beside large ones.
///
/// Red when the status of a session lies at the top of its title or in its
/// middle: at 150 % it ends a pixel above the title's letters.
#[test]
fn the_words_of_a_row_stand_on_one_line() {
    let place: Place = Place::new("baseline", &["main.rs"]);
    for (file, text) in [("docs/todo-levels.md", "- DONE a\n- TODO b\n"), (".claude/rules/human/code.md", "# Code")] {
        let path: PathBuf = place.folder.join(file);
        std::fs::create_dir_all(path.parent().expect("a file lies in a folder")).expect("the folder can be made");
        std::fs::write(path, text).expect("the file can be written");
    }
    place.programs.set_live(&[(7, "a", Some("Boss fight"), "busy", &place.folder)]);
    let mut program: Program<AppState> = place.start_and_look();
    start_session(&mut program, "Level loader");
    tap(&mut program, &RowKey::List(List::Todos));
    tap(&mut program, &RowKey::List(List::SkillsAndRules));
    tap(&mut program, &RowKey::Group("project".to_string()));
    for scaling in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
        program.set_px_per_epx(PxPerEpx(scaling));
        frame(&mut program);
        frame(&mut program);
        let ui: &PageUi = content(&program);
        let measure = program.assets().measure(PxPerEpx(scaling));
        let mut beside: Vec<String> = Vec::new();
        for row in ui.rows(PROJECT.rows) {
            // Each text, where it is and where its letters stand, in pixels.
            let words: Vec<(String, RectEpx, f32)> = ui
                .page
                .descendants(row)
                .filter(|node| ui.page.nodes[node.index()].kind == Kind::Label)
                .map(|node| {
                    let look = ui.runtime.resolved();
                    let (text, rect): (&str, RectEpx) = (ui.text_of(node).unwrap_or(""), ui.layout().expect("laid out").rect(node));
                    let baseline: Epx = measure.first_baseline(text, look.font_size(&ui.page, node).expect("a size"), None, look.font(&ui.page, node).map(|font| ui.page.str(font)));
                    (text.to_string(), rect, rect.y.0 * scaling + (baseline.0 * scaling).round())
                })
                .filter(|(text, rect, _)| !text.is_empty() && rect.h > Epx::ZERO)
                .collect();
            for (at, (text, rect, stands_on)) in words.iter().enumerate() {
                for (other, _, other_stands_on) in words[at + 1..].iter().filter(|(_, other, _)| other.y < rect.bottom() && rect.y < other.bottom()) {
                    // A hair apart is on one row of pixels: the text engine
                    // takes both to the same one, where their row has moved
                    // by a part of a pixel too.
                    assert!((stands_on - other_stands_on).abs() < 0.005, "at {scaling}: `{text}` at {stands_on}, `{other}` at {other_stands_on}");
                    beside.push(format!("{text} | {other}"));
                }
            }
        }
        for expected in ["Boss fight | busy", "Todos | 50%", "todo-levels.md | 50%", "docs | 50%", "Rules | 1"] {
            assert!(beside.iter().any(|line| line == expected), "`{expected}` in {beside:?}");
        }
    }
}

/// The side pane with its sessions, the question and the box for a name, for
/// a look by eye: `target/pictures/side_pane_sessions.png` and
/// `side_pane_new_session.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_sessions_are_drawn() {
    let place: Place = Place::new("drawn", &["main.rs", "todo-levels.md"]);
    place.programs.set_live(&[(7, "a", Some("Boss fight"), "busy", &place.folder), (8, "b", Some("Save files in the cloud, and a menu for them"), "idle", &place.folder)]);
    let mut program: Program<AppState> = place.start_and_look();
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let draw = |program: &mut Program<AppState>, name: &str| {
        for _ in 0..30 {
            frame(program);
        }
        gpu.draw_program(program).expect("the window is drawn").save_png(&Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
    };
    start_session(&mut program, "Level loader");
    tap(&mut program, &RowKey::List(List::Terminals));
    tap(&mut program, &RowKey::NewTerminal);
    draw(&mut program, "side_pane_sessions.png");
    tap(&mut program, &RowKey::Session("a".to_string()));
    tap(&mut program, &RowKey::NewSession);
    draw(&mut program, "side_pane_new_session.png");
}
