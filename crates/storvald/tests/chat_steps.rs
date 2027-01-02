//! The steps of Claude in a chat: one line for all of them between two messages,
//! and the sheet that a press on it opens (`src/steps.rs`, `src/steps_sheet.rs`).
//! The test says what Claude does.

use crate::{chat, place};

use std::time::{Duration, Instant};

use chat::*;
use place::*;
use serde_json::{Value, json};
use storvald::AppState;
use storvald::command_effects::{HEIGHT, WIDTH};
use storvald::sessions::chat_path;
use storvald::side_rows::RowKey;
use storvald::ui::chat_page;
use turbodot::{MotionSetting, MotionSettings, Program};
use turbodot::gogo::{Draw, Key, Kind, Mods, NodeId, NodeName, PointEpx, RectEpx, prop};
use turbodot::prelude::{Epx, ItemKey, PageUi};

/// Nodes of a chat's page.
const CHAT: chat_page::Names = chat_page::NAMES;

/// Claude begins to use the tool `name`, as its use `id`.
fn uses(claude: &ChatProgram, id: &str, name: &str, input: Value) {
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }] } }));
}

/// Claude runs `command`, which it says is for `title`.
fn runs(claude: &ChatProgram, id: &str, title: &str, command: &str) {
    uses(claude, id, "Bash", json!({ "command": command, "description": title }));
}

/// The use `id` of a tool ends, and gave back `text`.
fn ends(claude: &ChatProgram, id: &str, text: &str, is_error: bool) {
    claude.say(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": text, "is_error": is_error }] } }));
}

fn says(claude: &ChatProgram, words: &str) {
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": words }] } }));
}

/// The row `at` of the sheet's steps.
fn step_row(program: &Program<AppState>, session: &str, at: usize) -> Option<NodeId> {
    chat_ui(program, session).row_for_key(CHAT.step_rows, &ItemKey::from(at.to_string().as_str()))
}

/// Presses the row `at` of the sheet's steps.
fn press_step(program: &mut Program<AppState>, session: &str, at: usize) {
    until(program, |program| step_row(program, session, at).is_some());
    frame(program);
    let row: NodeId = step_row(program, session, at).expect("it shows");
    press(program, session, row);
}

/// What a file in `target/pictures` shows of the window.
fn draw(gpu: &turbodot::Gpu, program: &mut Program<AppState>, name: &str) {
    for _ in 0..30 {
        frame(program);
    }
    gpu.draw_program(program).expect("the window is drawn").save_png(&std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
}

/// The rows of the sheet, as a person sees them: the dot or the ring, the words,
/// how it ended and how long it ran.
#[track_caller]
fn steps_shown(program: &Program<AppState>, session: &str) -> Vec<String> {
    let ui: &PageUi = chat_ui(program, session);
    let layout = ui.layout().expect("laid out");
    let row = |row: NodeId| {
        let shown = ui.page.descendants(row).filter(|node| layout.rect(*node).h > Epx::ZERO && layout.rect(*node).w > Epx::ZERO);
        let word = |node: NodeId| match ui.page.nodes[node.index()].kind {
            Kind::Image if ui.runtime.is_picture_moving(node) => Some("runs".to_string()),
            Kind::Circle => {
                let [red, green, blue, _]: [u8; 4] = ui.runtime.resolved().get(&ui.page, node, prop::COLOR).expect("its color").0;
                Some(if green > red.max(blue) { "worked" } else if red > green.max(blue) { "failed" } else { "ended" }.to_string())
            }
            Kind::Label => ui.text_of(node).filter(|text| !text.is_empty()).map(str::to_string),
            _ => None,
        };
        shown.filter_map(word).collect::<Vec<String>>().join(" | ")
    };
    ui.rows(CHAT.steps).into_iter().map(row).collect()
}

fn title(program: &Program<AppState>, session: &str) -> String {
    chat_ui(program, session).text_of(CHAT.sheet_title).unwrap_or_default().to_string()
}

/// The step that shows in full, as Markdown.
fn step_in_full(program: &Program<AppState>, session: &str) -> String {
    chat_ui(program, session).source_of(CHAT.step_text).unwrap_or_default().to_string()
}

/// The line of steps that run, and no time in it yet.
fn running_line(words: &str, group: usize) -> String {
    format!("- [tool_running] [<span style='color:#E3E6EC'>{words} ›</span>](steps:{group})")
}

/// All that Claude does between two messages is one line, with a ring that turns
/// until the last of it ended, then a dot. The line says what runs, then what was
/// done and how many failed. Its dot is how the last one ended. A step that ran as
/// its `claude` ended was stopped. A new window shows the same lines.
///
/// Red when each command has a line of its own again, when a ring turns on beside
/// steps that ended, or when a failed one is not told of.
#[test]
fn all_steps_between_two_messages_are_one_line() {
    let place: Place = Place::new("steps_line", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Check it");
    says(&claude, "Both:\n\n- the build\n- the tests");
    runs(&claude, "t1", "Build", "cargo build");
    until(&mut program, |program| talk(program, &session).ends_with(&format!("- the tests\n\n{}", running_line("Build", 0))));
    runs(&claude, "t2", "Test", "cargo test");
    uses(&claude, "t3", "Read", json!({ "file_path": place.folder.join("boss.rs").display().to_string() }));
    until(&mut program, |program| talk(program, &session).ends_with(&format!("\n\n{}", running_line("Running 2 commands, reading boss.rs", 0))));
    frames(&mut program);
    assert_eq!(bullets(&program, &session), ["•", "•", "runs"]);

    ends(&claude, "t2", "", true);
    ends(&claude, "t3", "fn boss() {}", false);
    until(&mut program, |program| talk(program, &session).ends_with(&running_line("Build", 0)));
    ends(&claude, "t1", "", false);
    until(&mut program, |program| says_claude_thinks(program, &session));
    let first: String = steps_line("tool_worked", "Ran 2 commands, read boss.rs · 1 failed", 0);
    assert!(talk(&program, &session).ends_with(&first), "{}", talk(&program, &session));
    frames(&mut program);
    assert_eq!(bullets(&program, &session), ["•", "•", "worked"]);
    // It goes on in the same line, until Claude says something.
    runs(&claude, "t4", "", "git status");
    until(&mut program, |program| talk(program, &session).ends_with(&running_line("`git status`", 0)));
    ends(&claude, "t4", "", true);
    says(&claude, "Again.");
    runs(&claude, "t5", "", "cargo build");
    until(&mut program, |program| talk(program, &session).ends_with(&running_line("`cargo build`", 1)));
    claude.end("out of memory");
    until(&mut program, |program| talk(program, &session).ends_with("\n\n*Claude Code ended: out of memory*"));
    let said: String = talk(&program, &session);
    let lines: [String; 2] = [steps_line("tool_failed", "Ran 3 commands, read boss.rs · 2 failed", 0), steps_line("tool_failed", "`cargo build` · stopped", 1)];
    assert!(said.contains(&format!("\n\n{}\n\nAgain.\n\n{}\n\n*Claude", lines[0], lines[1])), "{said}");

    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| !talk(program, &session).is_empty());
    frames(&mut again);
    assert_eq!(talk(&again, &session), said);
    assert_eq!(bullets(&again, &session), ["•", "•", "failed", "failed"]);
}

/// From its second second on, the line of steps says how long the longest has run,
/// and the sheet says it of each. A command that the person is asked about runs
/// since they said yes. The time it took stays, in a new window too.
///
/// Red when a time stands still while the command runs or goes on once it ended,
/// or when it counts how long the person was away.
#[test]
fn steps_say_how_long_they_run() {
    let place: Place = Place::new("steps_times", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Check it");
    runs(&claude, "t1", "Build", "cargo build");
    runs(&claude, "t2", "Test", "cargo test");
    claude.say(json!({ "type": "control_request", "request_id": "r", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo test", "description": "Test" } } }));
    until(&mut program, |program| is_there(program, &session, CHAT.question));
    std::thread::sleep(Duration::from_millis(1100));
    until(&mut program, |program| talk(program, &session).contains("Running 2 commands 1s ›"));
    press(&mut program, &session, CHAT.allow);
    until(&mut program, |program| !is_there(program, &session, CHAT.question));
    press_last_link(&mut program, &session);
    frames(&mut program);
    let rows: Vec<String> = steps_shown(&program, &session);
    assert!(rows[0].starts_with("runs | Build | cargo build | ") && rows[1] == "runs | Test | cargo test", "the second runs since now: {rows:?}");
    until(&mut program, |program| steps_shown(program, &session)[1].ends_with(" | 1s"));
    ends(&claude, "t1", "", false);
    until(&mut program, |program| steps_shown(program, &session)[0].starts_with("worked | Build"));
    let ended: String = steps_shown(&program, &session)[0].clone();
    until(&mut program, |program| steps_shown(program, &session)[1].ends_with(" | 2s"));
    assert_eq!(steps_shown(&program, &session)[0], ended, "its time stands");
    ends(&claude, "t2", "", true);
    until(&mut program, |program| steps_shown(program, &session)[1].starts_with("failed | Test | cargo test | failed · "));
    let all: Vec<String> = steps_shown(&program, &session);
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| !talk(program, &session).is_empty());
    frames(&mut again);
    press_last_link(&mut again, &session);
    frames(&mut again);
    assert_eq!(steps_shown(&again, &session), all);
}

/// A press on the line of steps shows them over what was said, which stays where
/// it is. The rows follow while Claude works, and the title counts. The cross, a
/// press beside the sheet and Esc close it, and the box to write in has the
/// keyboard.
///
/// Red when the chat moves under the sheet, when a step that ended still shows as
/// running, or when a press on the sheet itself closes it.
#[test]
fn a_press_on_the_line_shows_the_steps_over_the_talk() {
    let place: Place = Place::new("steps_sheet", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Check it");
    says(&claude, "Now.");
    for (id, title, command) in [("t1", "Build", "cargo build"), ("t2", "", "git status"), ("t3", "Test", "cargo test")] {
        runs(&claude, id, title, command);
    }
    ends(&claude, "t2", "clean", false);
    until(&mut program, |program| talk(program, &session).contains("Running 2 commands"));
    frames(&mut program);
    let places = |program: &Program<AppState>| [CHAT.talk.node(), CHAT.doing_line.node(), CHAT.prompt.node()].map(|node| place_of(program, &session, node));
    let before: [RectEpx; 3] = places(&program);
    press_last_link(&mut program, &session);
    frames(&mut program);
    assert_eq!(places(&program), before, "nothing moves");
    assert_eq!(title(&program, &session), "2 running · 1 done");
    // Without the times, which a slow machine changes.
    let rows = |program: &Program<AppState>| -> Vec<String> {
        let without_time = |row: String| row.rsplit_once(" | ").filter(|(_, time)| time.strip_suffix('s').is_some_and(|seconds| seconds.parse::<u64>().is_ok())).map_or(row.clone(), |(rest, _)| rest.to_string());
        steps_shown(program, &session).into_iter().map(without_time).collect()
    };
    assert_eq!(rows(&program), ["worked | git status", "runs | Build | cargo build", "runs | Test | cargo test"]);

    ends(&claude, "t3", "", true);
    until(&mut program, |program| title(program, &session) == "1 running · 1 done · 1 failed");
    frames(&mut program);
    assert!(rows(&program)[1].starts_with("failed | Test"), "{:?}", rows(&program));
    // A press between two words of the sheet does nothing, one beside it closes it.
    let sheet: RectEpx = place_of(&program, &session, CHAT.sheet);
    tap_at(&mut program, PointEpx { x: sheet.x + Epx(4.0), y: sheet.bottom() - Epx(3.0) });
    frames(&mut program);
    assert!(is_there(&program, &session, CHAT.step_rows), "the sheet is no button");
    tap_at(&mut program, PointEpx { x: sheet.center().x, y: sheet.bottom() + Epx(20.0) });
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.sheet), "a press beside it");
    for letter in "ok".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    assert_eq!(chat_ui(&program, &session).text_of(CHAT.prompt), Some("ok"), "the box has the keyboard");
    press_last_link(&mut program, &session);
    frames(&mut program);
    press(&mut program, &session, CHAT.sheet_close);
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.sheet), "the cross");

    // Ctrl+F finds in the talk, which the sheet covers.
    press_last_link(&mut program, &session);
    frames(&mut program);
    program.key(Key::Char('f'), Mods { ctrl: true, ..Mods::NONE });
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.sheet) && is_there(&program, &session, CHAT.find.root));
}

/// The steps of a group show at the right of the talk, their middle level with the
/// line that was pressed, which stays in view. A list that grows moves no row while
/// there is room under it. One step in full is larger and in the middle of the talk,
/// with no "Run", and Esc leads back to the list where it was. What works in the
/// background, which a button under the talk opens, ends where the talk does.
///
/// Red when a list opens at the top of the chat or over the line that was pressed.
#[test]
fn a_list_opens_beside_the_line_that_was_pressed() {
    let place: Place = Place::new("steps_place", &["boss.rs"]);
    // "Agents" shows under the message once Claude Code said which model answers.
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 1, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Check it");
    let filler = |from: usize| (from..from + 8).map(|line| format!("{line}. One.")).collect::<Vec<_>>().join("\n\n");
    says(&claude, &filler(1));
    runs(&claude, "t1", "Build", "cargo build");
    runs(&claude, "t2", "Test", "cargo test");
    ends(&claude, "t1", "built", false);
    until(&mut program, |program| talk(program, &session).contains("'>Test ›"));
    frames(&mut program);
    let pressed: RectEpx = press_line_of(&mut program, &session, "Test ›");
    frames(&mut program);
    let area: RectEpx = place_of(&program, &session, CHAT.talk_area);
    let sheet = |program: &Program<AppState>| place_of(program, &session, CHAT.sheet);
    let list: RectEpx = sheet(&program);
    assert!((list.center().y - pressed.center().y).0.abs() < 1.5, "level with the press: {list:?} for {pressed:?}");
    assert!((area.right() - list.right() - Epx(12.0)).0.abs() < 0.5 && list.x > area.x + area.w * 0.4, "at the right, and the line shows: {list:?} in {area:?}");

    runs(&claude, "t3", "Look", "ls");
    until(&mut program, |program| steps_shown(program, &session).len() == 3);
    frames(&mut program);
    assert!(sheet(&program).y == list.y && sheet(&program).h > list.h, "its rows stay: {:?} after {list:?}", sheet(&program));
    let grown: RectEpx = sheet(&program);
    press_step(&mut program, &session, 0);
    frames(&mut program);
    let step: RectEpx = sheet(&program);
    let (middle, center): (PointEpx, PointEpx) = (area.center(), step.center());
    assert!((center.x - middle.x).0.abs() < 1.5 && (center.y - middle.y).0.abs() < 1.5 && step.w > grown.w, "one step: {step:?} in {area:?}");
    let ui: &PageUi = chat_ui(&program, &session);
    let buttons: Vec<&str> = ui.page.descendants(CHAT.step_text.node()).filter(|node| ui.page.nodes[node.index()].kind == Kind::Button).filter_map(|node| ui.text_of(node)).collect();
    assert!(buttons.contains(&"Copy") && !buttons.contains(&"Run"), "{buttons:?}");
    assert!(program.back());
    frames(&mut program);
    assert_eq!(sheet(&program), grown, "the list where it was");
    assert!(program.back());
    frames(&mut program);

    let tasks = |count: usize| json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": (0..count).map(|at| json!({ "task_id": at.to_string(), "task_type": "local_bash", "description": format!("Wait {at}") })).collect::<Vec<_>>() });
    claude.say(tasks(3));
    until(&mut program, |program| chat_ui(program, &session).text_of(CHAT.tasks_line) == Some("3 background tasks ›"));
    assert_eq!(chat_ui(&program, &session).text_of(CHAT.agents_count), Some("Agents: 0 · Tasks: 3"));
    frames(&mut program);
    press(&mut program, &session, CHAT.agents);
    frames(&mut program);
    let area: RectEpx = place_of(&program, &session, CHAT.talk_area);
    for count in [3, 40, 1] {
        claude.say(tasks(count));
        until(&mut program, |program| tasks_shown(program, &session).len() == count);
        frames(&mut program);
        let list: RectEpx = sheet(&program);
        assert!((area.bottom() - list.bottom() - Epx(12.0)).0.abs() < 0.5 && list.y >= area.y + Epx(11.5), "{count} tasks: {list:?} in {area:?}");
    }
}

/// A press on a task that works in the background shows its command and what it has
/// written so far, the newest lines in view, and more as it writes. It stays open,
/// with all it wrote, once it ended. A helper's shows what it was asked. Esc leads
/// back to those at work now, and "Stop" in a row stops that one and opens nothing.
///
/// Red when a press on a task does nothing, when what shows stands still while the
/// command writes on, or when the lines are gone as it ends.
#[test]
fn a_press_on_a_background_task_shows_what_it_wrote_so_far() {
    let place: Place = Place::new("steps_task", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Build it");
    // Claude Code's own file of it is outside the project.
    let output: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_task_{}.output", std::process::id()));
    std::fs::write(&output, "").expect("its file");
    let starts = |id: &str, tool: &str, input: Value, result: Value| {
        uses(&claude, id, tool, input);
        claude.say(json!({ "type": "user", "tool_use_result": result, "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": "started", "is_error": false }] } }));
    };
    let works = |ids: &[&str]| {
        let task = |id: &&str| json!({ "task_id": id, "task_type": if id.starts_with('b') { "local_bash" } else { "local_agent" }, "description": format!("Task {id}") });
        claude.say(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": ids.iter().map(task).collect::<Vec<_>>() }));
    };
    // The list of them comes before a tool's answer, and after it.
    works(&["b1"]);
    starts("t1", "Bash", json!({ "command": "cargo build\ncargo test", "run_in_background": true }), json!({ "backgroundTaskId": "b1", "backgroundOutputPath": output }));
    starts("t2", "Agent", json!({ "prompt": "Look at **both** levels" }), json!({ "status": "async_launched", "agentId": "a2" }));
    works(&["b1", "a2"]);
    until(&mut program, |program| chat_ui(program, &session).text_of(CHAT.tasks_line) == Some("1 agent, 1 background task ›"));
    frames(&mut program);
    press(&mut program, &session, CHAT.tasks_line);
    frames(&mut program);
    let press_task = |program: &mut Program<AppState>, at: usize| {
        let row: NodeId = chat_ui(program, &session).rows(CHAT.tasks)[at];
        press(program, &session, row);
        frames(program);
    };
    press_task(&mut program, 0);
    const COMMAND: &str = "```sh\ncargo build\ncargo test\n```\n\n";
    assert_eq!((title(&program, &session).as_str(), step_in_full(&program, &session)), ("Task b1", format!("{COMMAND}*It has written nothing yet.*")));
    assert!(is_there(&program, &session, CHAT.sheet_back) && !is_there(&program, &session, CHAT.tasks_list));
    std::fs::write(&output, "Compiling\n").expect("it writes");
    until(&mut program, |program| step_in_full(program, &session) == format!("{COMMAND}```\nCompiling\n```"));
    let lines: String = (1..=500).map(|line| format!("line {line}\n")).collect();
    std::fs::write(&output, &lines).expect("it writes on");
    until(&mut program, |program| step_in_full(program, &session).ends_with("\nline 500\n```"));
    frames(&mut program);
    assert!(step_in_full(&program, &session).contains("beside the chat](task:all)\n\n```\nline 101\n"), "its last 400");
    let ui: &PageUi = chat_ui(&program, &session);
    assert!(ui.scroll_range(CHAT.step_text.node()).y > Epx(1000.0) && ui.scroll_of(CHAT.step_text.node()) == ui.scroll_range(CHAT.step_text.node()), "the newest in view");

    // It ends with one more line, and the next list has no row of it.
    std::fs::write(&output, format!("{lines}done\n")).expect("its last line");
    works(&["a2"]);
    until(&mut program, |program| step_in_full(program, &session).ends_with("\ndone\n```"));
    assert!(chat_ui(&program, &session).text_of(CHAT.sheet_time).expect("its time").starts_with("Ended after "));
    frames(&mut program);
    assert!(program.back());
    frames(&mut program);
    assert_eq!(tasks_shown(&program, &session).iter().map(|(what, ..)| what.as_str()).collect::<Vec<_>>(), ["Task a2"]);
    press_task(&mut program, 0);
    assert_eq!(step_in_full(&program, &session), "Look at **both** levels\n\n*Its answer shows in the chat once it is done.*");
    assert!(program.back());
    frames(&mut program);
    let stop: NodeId = tasks_shown(&program, &session)[0].2.expect("its \"Stop\"");
    press(&mut program, &session, stop);
    frames(&mut program);
    assert!(is_there(&program, &session, CHAT.tasks_list) && !is_there(&program, &session, CHAT.step_text), "\"Stop\" opens nothing");
    until(&mut program, |_| claude.sent.lock().unwrap().iter().any(|line| line["request"]["subtype"] == "stop_task" && line["request"]["task_id"] == "a2"));
    assert!(program.back());
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.sheet));
    std::fs::remove_file(&output).expect("the file is deleted");
}

/// Presses all that the sheet has, in an order that looks random, while steps and
/// tasks come and end and one of them writes. No frame takes long, and Esc always
/// leads back to the chat.
///
/// Red when Storvald hangs as a person clicks around tasks.
#[test]
fn clicking_around_steps_and_tasks_never_hangs() {
    let place: Place = Place::new("steps_around", &["boss.rs"]);
    *place.programs.about_claude.lock().unwrap() = Some(AboutClaude { model: "claude-opus-5-6", effort: None, tokens: 1, room: 600_000 });
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Check it");
    let output: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_around_{}.output", std::process::id()));
    std::fs::write(&output, "").expect("its file");
    uses(&claude, "t", "Bash", json!({ "command": "cargo build" }));
    claude.say(json!({ "type": "user", "tool_use_result": { "backgroundTaskId": "b0", "backgroundOutputPath": output }, "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "content": "started", "is_error": false }] } }));
    let mut seed: u32 = 7;
    let mut random = |under: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as usize % under
    };
    let (mut longest, mut wrote): (Duration, String) = (Duration::ZERO, String::new());
    for round in 0..150 {
        match random(4) {
            0 => {
                let count: usize = random(5);
                claude.say(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": (0..count).map(|at| json!({ "task_id": format!("b{at}"), "task_type": "local_bash", "description": format!("Task {at}") })).collect::<Vec<_>>() }));
            }
            1 => {
                let id: String = format!("s{round}");
                runs(&claude, &id, "Look", "ls");
                if random(3) > 0 {
                    ends(&claude, &id, &"a line\n".repeat(random(900)), false);
                }
            }
            2 => {
                wrote.push_str(&format!("line {round}\n").repeat(random(200)));
                std::fs::write(&output, &wrote).expect("it writes");
            }
            _ => {}
        }
        let ui: &PageUi = chat_ui(&program, &session);
        let layout = ui.layout().expect("laid out");
        let rows = ui.rows(CHAT.steps).into_iter().chain(ui.rows(CHAT.tasks));
        let parts: Vec<RectEpx> = [CHAT.tasks_line, CHAT.agents, CHAT.sheet_back, CHAT.sheet_close, CHAT.sheet_shade, CHAT.step_text].into_iter().chain(rows).map(|node| layout.rect(node)).filter(|rect| rect.h > Epx::ZERO && rect.w > Epx::ZERO).collect();
        let began = std::time::Instant::now();
        match random(8) {
            0 => drop(program.back()),
            1 => press_last_link(&mut program, &session),
            _ if !parts.is_empty() => {
                let part: RectEpx = parts[random(parts.len())];
                tap_at(&mut program, PointEpx { x: part.x + part.w * (random(100) as f32 / 100.0), y: part.y + part.h * (random(100) as f32 / 100.0) });
            }
            _ => frame(&mut program),
        }
        longest = longest.max(began.elapsed());
    }
    for _ in 0..3 {
        if is_there(&program, &session, CHAT.sheet) {
            assert!(program.back());
            frames(&mut program);
        }
    }
    assert!(!is_there(&program, &session, CHAT.sheet), "Esc leads back to the chat");
    assert!(longest < Duration::from_secs(5), "a press took {longest:?}");
    std::fs::remove_file(&output).expect("the file is deleted");
}

/// A command that Claude sent to the background turns in the list of steps until it
/// ends, says for how long it has worked, and then how it ended. A press on it shows
/// what it wrote, also in a new window, which does not know how it ended.
///
/// Red when it shows as done the moment it began, when its time stands still, or
/// when a build that failed has a green dot.
#[test]
fn a_command_in_the_background_turns_until_it_ends() {
    let place: Place = Place::new("steps_background", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Build it");
    let output: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_background_{}.output", std::process::id()));
    std::fs::write(&output, "error: no boss\n").expect("its file");
    let works = |ids: &[&str]| claude.say(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": ids.iter().map(|id| json!({ "task_id": id, "task_type": "local_bash", "description": "Build" })).collect::<Vec<_>>() }));
    uses(&claude, "t1", "Bash", json!({ "command": "cargo build", "description": "Build", "run_in_background": true }));
    works(&["b1"]);
    claude.say(json!({ "type": "user", "tool_use_result": { "backgroundTaskId": "b1", "backgroundOutputPath": output }, "message": { "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "started", "is_error": false }] } }));
    runs(&claude, "t2", "Look", "ls");
    ends(&claude, "t2", "boss.rs", false);
    until(&mut program, |program| talk(program, &session).contains("Ran 2 commands"));
    frames(&mut program);
    press_last_link(&mut program, &session);
    frames(&mut program);
    assert!(steps_shown(&program, &session)[0].starts_with("runs | Build | cargo build | in the background · "), "{:?}", steps_shown(&program, &session));
    assert_eq!(steps_shown(&program, &session)[1], "worked | Look | ls");
    until(&mut program, |program| steps_shown(program, &session)[0].ends_with(" · 2s"));
    press_step(&mut program, &session, 0);
    frames(&mut program);
    const IN_FULL: &str = "```sh\ncargo build\n```\n\n```\nerror: no boss\n```";
    assert_eq!((title(&program, &session).as_str(), step_in_full(&program, &session).as_str()), ("Build", IN_FULL));
    assert!(program.back());
    frames(&mut program);
    assert_eq!(steps_shown(&program, &session).len(), 2, "back to the steps, not to the tasks");

    works(&[]);
    claude.say(json!({ "type": "user", "origin": { "kind": "task-notification" }, "message": { "content": "<task-notification>\n<task-id>b1</task-id>\n<status>failed</status>\n</task-notification>" } }));
    until(&mut program, |program| steps_shown(program, &session)[0] == "failed | Build | cargo build | in the background · failed");
    reply("It failed.").into_iter().for_each(|line| claude.say(line));
    until(&mut program, |program| talk(program, &session).ends_with("It failed."));
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    until(&mut again, |program| !talk(program, &session).is_empty());
    frames(&mut again);
    press_line_of(&mut again, &session, "Ran 2 commands");
    frames(&mut again);
    assert_eq!(steps_shown(&again, &session)[0], "ended | Build | cargo build | in the background");
    press_step(&mut again, &session, 0);
    frames(&mut again);
    assert_eq!(step_in_full(&again, &session), IN_FULL);
    std::fs::remove_file(&output).expect("the file is deleted");
}

/// The link over the last lines of a task opens all it wrote in a pane beside the
/// chat, in a file of the session.
///
/// Red when the first lines of a long build cannot be had while it runs.
#[test]
fn all_that_a_background_task_wrote_opens_beside_the_chat() {
    let place: Place = Place::new("steps_task_all", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Build it");
    let output: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_task_all_{}.output", std::process::id()));
    std::fs::write(&output, (1..=405).map(|line| format!("line {line}\n")).collect::<String>()).expect("its file");
    uses(&claude, "t1", "Bash", json!({ "command": "cargo build" }));
    claude.say(json!({ "type": "user", "tool_use_result": { "backgroundTaskId": "b1", "backgroundOutputPath": output }, "message": { "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "started", "is_error": false }] } }));
    claude.say(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": [{ "task_id": "b1", "task_type": "local_bash", "description": "Build" }] }));
    until(&mut program, |program| is_there(program, &session, CHAT.tasks_line));
    frames(&mut program);
    press(&mut program, &session, CHAT.tasks_line);
    frames(&mut program);
    let row: NodeId = chat_ui(&program, &session).rows(CHAT.tasks)[0];
    press(&mut program, &session, row);
    frames(&mut program);
    program.wheel(place_of(&program, &session, CHAT.step_text).center(), 1000.0, Mods::NONE);
    frames(&mut program);
    press_link_of_step(&mut program, &session);
    frames(&mut program);
    let said: String = format!(".storvald/sessions/{session}/said/cargo-build-b1.txt");
    assert_eq!(page(&program).open_files(), [chat_path(&session), said.clone()]);
    assert!(std::fs::read_to_string(place.folder.join(said)).expect("all of it").starts_with("line 1\nline 2\n"));
    std::fs::remove_file(&output).expect("the file is deleted");
}

/// A press on a step, or Enter on it, shows all of its command and what it wrote.
/// Esc goes back to the steps, closes them, and only then asks whether to stop
/// Claude. A step that runs stays the one that shows as others end, and then shows
/// what it wrote.
///
/// Red when a command of several lines comes back on one, when Esc closes too
/// much, or when another step takes the place of the one that shows.
#[test]
fn a_press_on_a_step_shows_all_of_it() {
    let place: Place = Place::new("steps_one", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Check it");
    runs(&claude, "t1", "Build", "cargo build\ncargo test");
    runs(&claude, "t2", "Wait", "sleep 9");
    runs(&claude, "t3", "Look", "ls");
    ends(&claude, "t1", "one\ntwo ✓", false);
    until(&mut program, |program| talk(program, &session).contains("Running 2 commands"));
    frames(&mut program);
    press_last_link(&mut program, &session);
    frames(&mut program);
    press_step(&mut program, &session, 0);
    frames(&mut program);
    assert_eq!((title(&program, &session).as_str(), step_in_full(&program, &session).as_str()), ("Build", "```sh\ncargo build\ncargo test\n```\n\n```\none\ntwo ✓\n```"));
    assert!(!is_there(&program, &session, CHAT.step_rows));
    assert!(program.back());
    frames(&mut program);
    assert!(is_there(&program, &session, CHAT.step_rows) && !is_there(&program, &session, CHAT.step_text), "back to the steps");

    // With the keyboard, from the row it came from: the next one runs.
    program.key(Key::Down, Mods::NONE);
    program.key(Key::Enter, Mods::NONE);
    frames(&mut program);
    assert_eq!(title(&program, &session), "Wait");
    assert!(step_in_full(&program, &session).ends_with("*Still running. What it writes shows once it is done.*"));
    ends(&claude, "t3", "boss.rs", false);
    until(&mut program, |program| talk(program, &session).contains("'>Wait"));
    frames(&mut program);
    assert!(title(&program, &session) == "Wait" && step_in_full(&program, &session).contains("Still running"), "another one ended");
    ends(&claude, "t2", "awake", false);
    until(&mut program, |program| step_in_full(program, &session) == "```sh\nsleep 9\n```\n\n```\nawake\n```");
    press(&mut program, &session, CHAT.sheet_back);
    frames(&mut program);
    assert_eq!(steps_shown(&program, &session).len(), 3);
    assert!(program.back());
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.sheet) && !is_there(&program, &session, CHAT.stop_asked), "Esc closes the sheet, and no more");
    assert!(program.back());
    frames(&mut program);
    assert!(is_there(&program, &session, CHAT.stop_asked), "Claude works on");
}

/// A group of one step shows that one at once. A file that Claude read opens in
/// its pane, from the line of steps and from the sheet.
///
/// Red when a press has to be made twice for one command, or a read file shows an
/// empty sheet.
#[test]
fn a_step_that_read_a_file_opens_it() {
    let place: Place = Place::new("steps_read", &["boss.rs", "sky.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    let reads = |id: &str, file: &str| {
        uses(&claude, id, "Read", json!({ "file_path": place.folder.join(file).display().to_string() }));
        ends(&claude, id, "fn a() {}", false);
    };
    say(&mut program, "Look");
    runs(&claude, "t1", "Look", "ls");
    ends(&claude, "t1", "", false);
    until(&mut program, |program| says_claude_thinks(program, &session) && talk(program, &session).contains("'>Look ›"));
    frames(&mut program);
    press_last_link(&mut program, &session);
    frames(&mut program);
    assert!(title(&program, &session) == "Look" && !is_there(&program, &session, CHAT.sheet_back), "its one step, with nothing to go back to");
    assert!(step_in_full(&program, &session).ends_with("*It wrote nothing.*"));
    assert!(program.back());
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.sheet));

    reads("t2", "boss.rs");
    until(&mut program, |program| talk(program, &session).contains("Ran a command, read boss.rs"));
    frames(&mut program);
    press_last_link(&mut program, &session);
    frames(&mut program);
    press_step(&mut program, &session, 1);
    frames(&mut program);
    assert_eq!(page(&program).open_files(), [chat_path(&session), "boss.rs".to_string()]);
    // The chat shows again, its sheet closed: one file that was read opens from
    // the line itself.
    program.key(Key::TabBack, Mods { ctrl: true, shift: true, ..Mods::NONE });
    frames(&mut program);
    says(&claude, "And the sky.");
    reads("t3", "sky.rs");
    until(&mut program, |program| talk(program, &session).contains("Read sky.rs"));
    frames(&mut program);
    assert!(!is_there(&program, &session, CHAT.sheet));
    press_last_link(&mut program, &session);
    frames(&mut program);
    assert!(page(&program).open_files().contains(&"sky.rs".to_string()), "{:?}", page(&program).open_files());
}

/// More than 400 lines of a step open in a pane beside the chat, which the next
/// such text takes over. The chat's pane closed, the text has the room.
///
/// Red when a press does nothing, when each long text opens one more tab, or when a
/// chat's file holds a whole build.
#[test]
fn a_long_text_opens_beside_the_chat() {
    let place: Place = Place::new("steps_long", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Build it");
    let said = |name: &str| -> String { format!(".storvald/sessions/{session}/said/{name}") };
    let chat: String = chat_path(&session);
    let opens = |program: &mut Program<AppState>, id: &str, command: &str| {
        let wrote: String = (1..=500).map(|line| format!("{command} {line}\n")).collect();
        runs(&claude, id, "", command);
        ends(&claude, id, &wrote, false);
        says(&claude, &format!("{command} is over."));
        runs(&claude, &format!("{id}w"), "", "wait");
        until(program, |program| talk(program, &session).contains(&format!("{command} is over.\n\n- [tool_running]")));
        frames(program);
        press_line_of(program, &session, &format!("{command} ›"));
        frames(program);
        let shown: String = step_in_full(program, &session);
        assert!(shown.contains(&format!("\n{command} 400\n```")) && !shown.contains(&format!("{command} 401")), "{shown}");
        press_link_of_step(program, &session);
        frames(program);
    };
    opens(&mut program, "toolu_01bbbbbb", "build");
    assert!(std::fs::read_to_string(place.folder.join(said("build-bbbbbb.txt"))).expect("all of it is on the disk").ends_with("build 500"));
    assert_eq!((page(&program).open_files(), page(&program).temporary_files()), (&[chat.clone(), said("build-bbbbbb.txt")][..], &[said("build-bbbbbb.txt")][..]));
    let pane = |program: &Program<AppState>, path: &str| rect(program, content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("its pane"));
    let (left, right): (RectEpx, RectEpx) = (pane(&program, &chat), pane(&program, &said("build-bbbbbb.txt")));
    assert!(left.w > Epx(100.0) && right.x >= left.right(), "both show, side by side: {left:?} {right:?}");
    press(&mut program, &session, CHAT.sheet_close);
    frames(&mut program);
    ends(&claude, "toolu_01bbbbbbw", "", false);
    says(&claude, "Now the other.");
    opens(&mut program, "toolu_01cccccc", "test");
    assert_eq!(page(&program).open_files(), [chat, said("test-cccccc.txt")], "the next one takes its place");

    press(&mut program, &session, CHAT.prompt);
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frames(&mut program);
    assert_eq!(page(&program).open_files(), [said("test-cccccc.txt")]);
    assert_eq!(rect(&program, PROJECT.none_open).h, Epx::ZERO, "\"Press a file to open it here.\" beside an open file");
    let text: RectEpx = pane(&program, &said("test-cccccc.txt"));
    assert!(text.x <= left.x + Epx(1.0) && text.right() >= right.right() - Epx(1.0), "{text:?} in place of {left:?} and {right:?}");
}

/// A chat that an older Storvald kept has its commands in groups too, with what it
/// kept of each.
///
/// Red when the talk of last month is a wall of commands, or a line that a crash
/// tore takes the steps after it away.
#[test]
fn a_chat_from_before_has_groups() {
    let place: Place = Place::new("steps_old", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    say(&mut program, "Check it");
    frames(&mut program);
    program.quitting();
    drop(program);
    let piece = |by: &str, text: &str| json!({ "at": "2026-12-20T10:00:00", "by": by, "text": text }).to_string();
    let old: [String; 7] = [
        piece("you", "Check it"),
        piece("tool", "Bash `cargo build`\n\n```\nok\n```"),
        "{\"at\":\"2026-12-20T10:0".to_string(),
        piece("tool", "Read [boss.rs](</boss.rs>)"),
        piece("claude", "It builds."),
        piece("tool", "Which color? **Red**"),
        piece("tool", "Bash **Test ✓**: failed  \n`cargo test --workspace …`"),
    ];
    std::fs::write(place.folder.join(chat_path(&session)), old.join("\n")).expect("the file can be written");
    let mut program: Program<AppState> = place.start();
    until(&mut program, |program| !talk(program, &session).is_empty());
    frames(&mut program);
    let lines: [&str; 2] = ["- [<span style='color:#9AA3AD'>Ran a command, read boss.rs ›</span>](steps:0)", "- Which color? **Red**\n- [tool_failed] [<span style='color:#9AA3AD'>Test ✓ · failed ›</span>](steps:1)"];
    assert_eq!(talk(&program, &session), format!("> Check it\n\n{}\n\nIt builds.\n\n{}", lines[0], lines[1]));
    press_last_link(&mut program, &session);
    frames(&mut program);
    assert_eq!(step_in_full(&program, &session), "`cargo test --workspace …`\n\n*Only the start of this command was kept.*\n\n*It wrote nothing.*");
    assert!(program.back());
    frames(&mut program);
    press_line_of(&mut program, &session, "Ran a command");
    frames(&mut program);
    assert_eq!(steps_shown(&program, &session), ["ended | cargo build", "ended | Read boss.rs"]);
    press_step(&mut program, &session, 0);
    frames(&mut program);
    assert_eq!(step_in_full(&program, &session), "`cargo build`\n\n```\nok\n```");
}

/// Presses the line of steps whose words start with `words`.
#[track_caller]
fn press_line_of(program: &mut Program<AppState>, session: &str, words: &str) -> RectEpx {
    let ui: &PageUi = chat_ui(program, session);
    let line: RectEpx = ui.draws.iter().find_map(|draw| if let Draw::RichText { rect, rich, .. } = draw { ui.page.rich(*rich).text().starts_with(words).then_some(*rect) } else { None }).unwrap_or_else(|| panic!("no line with {words}"));
    let at: PointEpx = PointEpx { x: line.x + Epx(10.0), y: line.center().y };
    program.hover(at);
    tap_at(program, at);
    line
}

/// Where the words `words` of the talk start, across.
fn words_start(program: &Program<AppState>, session: &str, words: &str) -> Epx {
    let ui: &PageUi = chat_ui(program, session);
    let found: Option<Epx> = ui.draws.iter().find_map(|draw| if let Draw::RichText { rect, rich, .. } = draw { ui.page.rich(*rich).text().contains(words).then_some(rect.x) } else { None });
    found.unwrap_or_else(|| panic!("`{words}` shows"))
}

/// A command that takes longer has an effect in place of its ring, in a bullet
/// that is wide enough, and one picture of it follows the other. The command's
/// words move right for it, and back once the command ended.
///
/// Red when the effect covers the words, stands still, or stays.
#[test]
fn a_command_that_takes_longer_has_an_effect_in_place_of_its_ring() {
    let place: Place = Place::new("effect", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    set_has_effects(&program, true);
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Run the tests");
    runs(&claude, "t1", "Run all tests", "cargo test");
    until(&mut program, |program| talk(program, &session).contains("[tool_running]"));
    let (began, with_ring): (Instant, Epx) = (Instant::now(), words_start(&program, &session, "Run all tests"));
    until(&mut program, |program| talk(program, &session).contains("[tool_effect]"));
    assert!(began.elapsed() > Duration::from_millis(1500), "a ring for the first two seconds: {:?}", began.elapsed());
    frame(&mut program);
    let ui: &PageUi = chat_ui(&program, &session);
    let rows: Vec<NodeId> = ui.rows_in_view(CHAT.talk_tool_effect_bullet).to_vec();
    assert_eq!(rows.len(), 1);
    let effect = CHAT.talk_tool_effect_bullet.at(rows[0]).effect;
    let (drawn, words): (RectEpx, Epx) = (ui.layout().expect("laid out").rect(effect), words_start(&program, &session, "Run all tests"));
    assert_eq!((drawn.w, drawn.h), (Epx(WIDTH as f32), Epx(HEIGHT as f32)), "the page gives an effect the room it is drawn for");
    assert!(words > drawn.right() && words > with_ring + Epx(40.0), "{words:?} right of {drawn:?}, {with_ring:?} with the ring");
    let picture = |program: &Program<AppState>| -> Vec<Draw> { chat_ui(program, &session).page.surface_commands(effect).to_vec() };
    let first: Vec<Draw> = picture(&program);
    until(&mut program, |program| picture(program) != first && !picture(program).is_empty());
    // A person who asked their PC for less motion has the ring, which stands.
    let usual: MotionSettings = program.motion_settings();
    program.set_motion_settings(MotionSettings { other_anims: MotionSetting::Off, ..usual });
    until(&mut program, |program| talk(program, &session).contains("[tool_running]"));
    // So has the chat that is opened again meanwhile.
    program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
    frames(&mut program);
    set_has_effects(&program, true);
    let row: RowKey = session_key(&program, 0);
    tap(&mut program, &row);
    until(&mut program, |program| talk(program, &session).contains("[tool_"));
    frames(&mut program);
    assert!(talk(&program, &session).contains("[tool_running]"), "{}", talk(&program, &session));
    program.set_motion_settings(usual);
    until(&mut program, |program| talk(program, &session).contains("[tool_effect]"));
    ends(&claude, "t1", "ok", false);
    until(&mut program, |program| talk(program, &session).contains("[tool_worked]"));
    frame(&mut program);
    assert!(chat_ui(&program, &session).rows_in_view(CHAT.talk_tool_effect_bullet).is_empty());
    assert_eq!(words_start(&program, &session, "Run all tests"), with_ring);
}

/// The line of a group while it runs and after, its steps in the sheet, one of
/// them in full, and what works beside Claude.
#[test]
#[ignore = "needs a GPU, and a person to look at target/pictures/steps_*.png"]
fn steps_are_drawn() {
    let place: Place = Place::new("steps_drawn", &["boss.rs"]);
    let (mut program, session) = with_chat(&place);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let claude: ChatProgram = place.programs.chat(0);
    say(&mut program, "Make the boss fire in a ring");
    says(&claude, "I look at how the boss fires now.");
    for (at, (title, command)) in [("Find where the boss fires", "git grep -n \"fn fire\" -- src"), ("Look at the levels", "ls levels && cat levels/first.toml"), ("", "git status --short")].into_iter().enumerate() {
        runs(&claude, &format!("a{at}"), title, command);
        ends(&claude, &format!("a{at}"), "src/boss.rs:12: fn fire() {\n", false);
    }
    uses(&claude, "read", "Read", json!({ "file_path": place.folder.join("boss.rs").display().to_string(), "offset": 12 }));
    ends(&claude, "read", "fn fire() {}", false);
    says(&claude, "It fires one shot. I give it a **ring** of eight, then run the tests.");
    claude.say(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "edit", "name": "Edit", "input": { "file_path": place.folder.join("boss.rs").display().to_string() } }] } }));
    claude.say(json!({ "type": "user", "tool_use_result": { "structuredPatch": [{ "oldStart": 12, "oldLines": 3, "newStart": 12, "newLines": 5, "lines": [" fn fire() {", "-    shoot(0.0);", "+    for at in 0..8 {", "+        shoot(at as f32 * 45.0);", "+    }", " }"] }] }, "message": { "content": [{ "type": "tool_result", "tool_use_id": "edit", "content": "updated", "is_error": false }] } }));
    runs(&claude, "t1", "Run the boss's tests and say which of them fail, with the whole of what each one printed before it stopped", "cargo test -p game boss:: -- --nocapture 2>&1 | tail -40");
    ends(&claude, "t1", "running 18 tests\ntest boss::fires_a_ring ... FAILED\n\nfailures:\n    boss::fires_a_ring\n", true);
    for (id, title, command) in [("t2", "Run the boss's tests", "cargo test -p game boss::"), ("t3", "Look for warnings", "cargo clippy --workspace"), ("t4", "", "cargo build --release")] {
        runs(&claude, id, title, command);
    }
    until(&mut program, |program| talk(program, &session).contains("Running 3 commands"));
    std::thread::sleep(Duration::from_millis(1100));
    draw(&gpu, &mut program, "steps_running.png");
    set_has_effects(&program, true);
    for picture in 1..=2 {
        until(&mut program, |program| talk(program, &session).contains("[tool_effect]"));
        std::thread::sleep(Duration::from_millis(600));
        draw(&gpu, &mut program, &format!("steps_effect_{picture}.png"));
    }
    set_has_effects(&program, false);
    press_last_link(&mut program, &session);
    draw(&gpu, &mut program, "steps_sheet.png");
    ends(&claude, "t2", &(1..=18).map(|line| format!("test boss::fires_a_ring_{line} ... ok\n")).collect::<String>(), false);
    draw(&gpu, &mut program, "steps_sheet_later.png");
    press_step(&mut program, &session, 1);
    draw(&gpu, &mut program, "steps_one.png");
    assert!(program.back(), "Esc");
    press_step(&mut program, &session, 0);
    draw(&gpu, &mut program, "steps_change.png");
    press(&mut program, &session, CHAT.sheet_close);
    let task = |id: &str, kind: &str, what: &str| json!({ "task_id": id, "task_type": kind, "description": what, "subagent_type": (kind == "local_agent").then_some("general-purpose") });
    claude.say(json!({ "type": "system", "subtype": "background_tasks_changed", "tasks": [task("1", "local_agent", "Review the levels"), task("2", "local_bash", "Build the game")] }));
    ends(&claude, "t3", "", false);
    ends(&claude, "t4", "", false);
    draw(&gpu, &mut program, "steps_tasks_line.png");
    let output: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_steps_drawn_{}.output", std::process::id()));
    std::fs::write(&output, (1..=420).map(|number| format!("   Compiling part_{number} v0.1.0\n")).collect::<String>()).expect("the build writes");
    uses(&claude, "t5", "Bash", json!({ "command": "cargo build --release 2>&1", "description": "Build the game" }));
    claude.say(json!({ "type": "user", "tool_use_result": { "backgroundTaskId": "2", "backgroundOutputPath": output }, "message": { "content": [{ "type": "tool_result", "tool_use_id": "t5", "content": "started", "is_error": false }] } }));
    frames(&mut program);
    press(&mut program, &session, CHAT.tasks_line);
    draw(&gpu, &mut program, "steps_tasks.png");
    let build: NodeId = chat_ui(&program, &session).rows(CHAT.tasks)[1];
    press(&mut program, &session, build);
    draw(&gpu, &mut program, "steps_task.png");
    press(&mut program, &session, CHAT.sheet_close);
    frames(&mut program);
    press_last_link(&mut program, &session);
    draw(&gpu, &mut program, "steps_background.png");
    std::fs::remove_file(&output).expect("the file is deleted");
}
