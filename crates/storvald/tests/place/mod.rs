//! A project in a folder of one test's own, open in Storvald with no window,
//! no `claude` and no terminal: the programs beside Storvald are a stand-in
//! that says what runs, keeps what was started, and answers in a chat as a
//! recorded Claude Code did.
#![allow(dead_code)]

pub mod own_folder;
pub mod releases;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use storvald::claude_code::{LiveSession, ProgramStart, RunsIn};
use storvald::conversations::folder_of_project;
use storvald::live_program::RinkoPlaces;
use storvald::needed::Needed;
use storvald::programs::{Console, ConsoleSize, FromConsole, FromProgram, HearConsole, HearProgram, Programs};
use storvald::project_page::ProjectPage;
use storvald::shell_page::ShellPage;
use storvald::side_rows::{List, RowKey};
use storvald::terminal::{Run, terminal_of_path};
use storvald::update::{OwnProgram, Releases};
use storvald::pane_kind::project_and_path;
use storvald::ui::{go_to_page, project_page, project_tree_page, shell_page};
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use turbodot::{Program, WindowId, WindowsAsk};
use turbodot::gogo::{Buttons, Kind, Mods, NodeId, NodeName, Phase, PointEpx, RectEpx, SizeEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};

use own_folder::own_folder;

/// Nodes of the window's page.
pub const SHELL: shell_page::Names = shell_page::NAMES;
/// Nodes of a project's page.
pub const PROJECT: project_page::Names = project_page::NAMES;
/// The names of the tree's page, in the pane "Project" of a project's page.
pub const TREE: project_tree_page::Names = project_tree_page::NAMES;

pub const GO_TO: go_to_page::Names = go_to_page::NAMES;

/// The box that shows the page of the tab in use: Home's, or a project's.
pub fn shown_box(program: &Program<AppState>) -> NodeId {
    let shell: &PageUi = program.ui();
    match shell.picked_tab(SHELL.top) {
        Some(shell_page::TopPane::Project(key)) => SHELL.projects.at(shell.row_for_key(SHELL.top, &key).expect("its pane")).content,
        _ => SHELL.home_content,
    }
}

/// The tab of Home.
pub fn home_tab(program: &Program<AppState>) -> NodeId {
    tab_of_pane(program, SHELL.home)
}

/// The tab of the open project at `at`, in the order they were opened.
pub fn project_tab(program: &Program<AppState>, at: usize) -> NodeId {
    tab_of_pane(program, program.ui().rows(SHELL.projects)[at])
}

/// Whether Claude works in a project as its tab says, for each open project in
/// the order they were opened: a ring turns in the place of its letter.
///
/// Red here when a ring shows and stands still, or a tab has both or neither.
#[track_caller]
pub fn claude_works_by_tabs(program: &Program<AppState>) -> Vec<bool> {
    let shell: &PageUi = program.ui();
    let has_ring = |at: usize| {
        let ring: NodeId = shell.page.descendants(project_tab(program, at)).find(|node| shell.page.nodes[node.index()].kind == Kind::Image && shell.page.str(shell.page.nodes[node.index()].name).ends_with("busy")).expect("each tab has a ring");
        let is_shown: bool = shell.layout().expect("laid out").rect(ring).w > Epx::ZERO;
        assert_eq!(shell.runtime.is_picture_moving(ring), is_shown, "the ring turns while it shows");
        let plate: NodeId = shell.page.descendants(project_tab(program, at)).find(|node| shell.page.str(shell.page.nodes[node.index()].name).ends_with("letterPlate")).expect("each tab has a letter");
        assert_eq!(shell.layout().expect("laid out").rect(plate).w > Epx::ZERO, !is_shown, "the letter shows while the ring does not");
        is_shown
    };
    (0..shell.rows(SHELL.projects).len()).map(has_ring).collect()
}

/// The tab of `pane`, Home's or a project's: the one with its name.
fn tab_of_pane(program: &Program<AppState>, pane: NodeId) -> NodeId {
    let shell: &PageUi = program.ui();
    let name: String = match shell.row_key(pane) {
        Some(ItemKey::Str(path)) => Path::new(path).file_name().expect("a project has a folder").to_string_lossy().into_owned(),
        _ => "Home".to_string(),
    };
    let strip: NodeId = shell.strip_of_pane(pane).expect("its strip");
    let is_its = |tab: &NodeId| shell.page.descendants(*tab).any(|node| shell.text_of(node) == Some(&name));
    shell.runtime.tab_rows(&shell.page, strip).into_iter().find(is_its).expect("a tab with its name")
}

/// The page of the Ctrl+P box over the project's page under the tabs, or over
/// Home. `None`: the box does not show.
pub fn go_to_ui(program: &Program<AppState>) -> Option<&PageUi> {
    program.child_page_ui_in(&[shown_box(program), PROJECT.go_to.node()]).filter(|_| page_of_project(program).is_some()).or_else(|| program.child_page_ui(SHELL.go_to))
}

/// The files the Ctrl+P box lists, each with its project's folder; the box
/// shows.
pub fn files_to_go_to(program: &Program<AppState>) -> Vec<(PathBuf, String)> {
    let ui: &PageUi = go_to_ui(program).expect("the Ctrl+P box shows");
    let of = |row: NodeId| if let Some(ItemKey::Str(key)) = ui.row_key(row) { Some(project_and_path(key, Path::new(""))) } else { None };
    ui.rows(GO_TO.rows).into_iter().filter_map(of).map(|(project, path)| (project.to_path_buf(), path.to_string())).collect()
}

/// The programs beside Storvald, as a test says they are.
#[derive(Default)]
pub struct StandIn {
    pub has_claude: bool,
    pub live: Mutex<Vec<LiveSession>>,
    /// The programs in terminals, in the order they were started, with the
    /// ids 100, 101, ….
    pub started: Mutex<Vec<ConsoleProgram>>,
    /// The ids of those of them that have started one that still runs.
    pub at_work: Mutex<Vec<u32>>,
    /// The programs over another: `(7, 100)` was started by the one with the
    /// id 100.
    pub over: Mutex<Vec<(u32, u32)>>,
    /// Whether its consoles write their screen again after a new size: a test
    /// does it then, as Windows' console would.
    pub shows_consoles_again: std::sync::atomic::AtomicBool,
    /// Why no program starts in a terminal. Empty: it does.
    pub no_console: Mutex<String>,
    /// The chats' `claude`s that were started, in their order.
    pub chats: Mutex<Vec<ChatProgram>>,
    /// No chat's `claude` starts while a test holds it: what they run in is
    /// not there yet (`Programs::get_ready`).
    pub starts: Mutex<()>,
    /// Why what they run in does not start. Empty: it does.
    pub not_ready: Mutex<String>,
    /// What a chat's `claude` answers: a recorded one (`recorded`), from its
    /// first line on. Empty: what a test has it say (`ChatProgram::say`).
    pub recorded: Mutex<Vec<(bool, Value)>>,
    /// What a chat's `claude` says of itself when Storvald asks, which it does
    /// at its start and after each turn. `None`: nothing, as an older one.
    pub about_claude: Arc<Mutex<Option<AboutClaude>>>,
    /// The programs that have a window, or an editor's over them.
    pub with_window: Mutex<Vec<u32>>,
    /// Those that run in VS Code.
    pub in_vs_code: Mutex<Vec<u32>>,
    pub shown: Mutex<Vec<u32>>,
    /// The drive of the project has no recycle bin.
    pub has_no_bin: std::sync::atomic::AtomicBool,
    /// What was put into the bin, by its name, and deleted for good. Not the
    /// PC's own bin: each is gone from the test's folder.
    pub deleted: Mutex<Vec<(String, bool)>>,
    /// Why nothing can be deleted. Empty: it can.
    pub no_delete: Mutex<String>,
    /// What was shown in the PC's file manager.
    pub shown_in_folder: Mutex<Vec<PathBuf>>,
    /// Why no template can be fetched. Empty: it can.
    pub no_template: Mutex<String>,
    /// The programs Storvald needs that the PC has not.
    pub missing: Mutex<Vec<Needed>>,
    /// Has the next look for those wait until the other end is gone.
    pub next_look_waits: Mutex<Option<Receiver<()>>>,
    /// The file of the person's own Rinko. `None`: they have none.
    pub rinko: Mutex<Option<PathBuf>>,
}

/// Which model answers in a chat, and how full its memory of the chat is.
#[derive(Clone, Copy)]
pub struct AboutClaude {
    pub model: &'static str,
    pub effort: Option<&'static str>,
    pub tokens: u64,
    pub room: u64,
}

/// The program in a terminal, as a test sees it.
#[derive(Clone)]
pub struct ConsoleProgram {
    pub start: ProgramStart,
    /// How large its console is, each size it had.
    pub sizes: Arc<Mutex<Vec<(u16, u16)>>>,
    /// Whether a test has it write its screen again after a new size, as
    /// Windows' console does.
    shows_itself_again: bool,
    /// What it heard of its keyboard and its mouse.
    heard: Arc<Mutex<Vec<u8>>>,
    /// Its terminal. `None`: it has ended, or its console was closed.
    hear: Arc<Mutex<Option<HearConsole>>>,
}

impl ConsoleProgram {
    /// It writes `words`.
    pub fn write(&self, words: &str) {
        (self.hear.lock().unwrap().as_mut().expect("it runs"))(FromConsole::Wrote(words.as_bytes().to_vec()));
    }

    /// It ends, for the reason `why`: "" for a plain end.
    pub fn end(&self, why: &str) {
        (self.hear.lock().unwrap().take().expect("it runs"))(FromConsole::Ended(why.to_string()));
    }

    pub fn is_running(&self) -> bool {
        self.hear.lock().unwrap().is_some()
    }

    /// Whether `words` are among what it heard and `take_heard` did not take.
    pub fn has_heard(&self, words: &str) -> bool {
        String::from_utf8_lossy(&self.heard.lock().unwrap()).contains(words)
    }

    /// What it heard since the last call, as text.
    pub fn take_heard(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.heard.lock().unwrap())).expect("letters")
    }
}

/// The console of such a program.
struct StandInConsole {
    pid: u32,
    program: ConsoleProgram,
}

impl Console for StandInConsole {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn write(&self, bytes: Vec<u8>) {
        self.program.heard.lock().unwrap().extend(bytes);
    }

    fn resize(&self, size: ConsoleSize) {
        self.program.sizes.lock().unwrap().push((size.columns, size.lines));
    }

    fn shows_itself_again(&self) -> bool {
        self.program.shows_itself_again
    }
}

impl Drop for StandInConsole {
    /// The program of a console that closes ends.
    fn drop(&mut self) {
        // Held by the program's own last word (`ConsoleProgram::end`), which
        // comes to this end too.
        if let Ok(mut hear) = self.program.hear.try_lock()
            && let Some(mut hear) = hear.take()
        {
            hear(FromConsole::Ended("closed".to_string()));
        }
    }
}

/// A chat's `claude`, as a test sees it.
#[derive(Clone)]
pub struct ChatProgram {
    pub start: ProgramStart,
    /// What it was asked to answer with: another model, an effort.
    pub picks: Arc<Mutex<Vec<Value>>>,
    /// Its asks for a name for the chat (`Agent::name_after`).
    pub asked_for_a_name: Arc<Mutex<Vec<Value>>>,
    /// The lines Storvald sent it.
    pub sent: Arc<Mutex<Vec<Value>>>,
    hear: Arc<Mutex<HearProgram>>,
    /// Its input was closed: it ends.
    pub is_let_go: Arc<std::sync::atomic::AtomicBool>,
}

impl ChatProgram {
    /// It writes `line`.
    pub fn say(&self, line: Value) {
        (self.hear.lock().unwrap())(FromProgram::Line(line.to_string()));
    }

    /// It ends, `why` in its own words.
    pub fn end(&self, why: &str) {
        (self.hear.lock().unwrap())(FromProgram::Ended(why.to_string()));
    }

    /// What follows `word` in its call.
    pub fn arg_after(&self, word: &str) -> Option<String> {
        self.start.args.iter().position(|arg| arg == word).map(|found| self.start.args[found + 1].clone())
    }

    /// The words of what the person said to it, in order.
    pub fn messages(&self) -> Vec<String> {
        let words = |line: &Value| line["message"]["content"].as_array()?.iter().find_map(|part| part["text"].as_str().map(str::to_string));
        self.sent.lock().unwrap().iter().filter(|line| line["type"] == "user").filter_map(words).collect()
    }
}

/// The lines of a recorded chat with Claude Code, each with whether it was
/// sent to it (`true`) or came from it. `folder` is the project's: the
/// recording says `{PROJECT}`.
pub fn recorded(folder: &Path) -> Vec<(bool, Value)> {
    read_record(include_str!("../streams/claude-code-2.1.352.jsonl"), folder)
}

/// As `recorded`: a talk in which Claude asks questions with choices. One is
/// answered, two are answered together (several picked, and the person's own
/// words), one is passed over.
pub fn recorded_choices(folder: &Path) -> Vec<(bool, Value)> {
    read_record(include_str!("../streams/claude-code-2.1.352-choices.jsonl"), folder)
}

fn read_record(lines: &str, folder: &Path) -> Vec<(bool, Value)> {
    let folder: String = folder.display().to_string().replace('\\', "/");
    lines
        .replace("{PROJECT}", &folder)
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("a line of JSON"))
        .map(|line| (line["way"] == "in", line["line"].clone()))
        .collect()
}

/// What a chat's `claude` answers to `request`, when it is about its models:
/// Opus with three efforts, Haiku with none, and an older one. One picked
/// answers from then on (`about_claude`); "gone" is refused. An older
/// `claude`, which says nothing of itself, knows none of these.
fn models_answer(request: &Value, about_claude: &Mutex<Option<AboutClaude>>) -> Option<Value> {
    use serde_json::json;
    let mut about = about_claude.lock().unwrap();
    let model = |id: &str, model: &str, efforts: &[&str], is_older: bool| json!({ "value": id, "resolvedModel": model, "supportedEffortLevels": efforts, "overflow": is_older });
    match (request["subtype"].as_str()?, about.as_mut()) {
        ("list_models" | "set_model" | "apply_flag_settings", None) => Some(json!({ "error": "Unknown request" })),
        ("list_models", _) => Some(json!({ "models": [model("default", "claude-opus-5-6", &[], false), model("opus", "claude-opus-5-6", &["low", "high", "xhigh"], false), model("haiku", "claude-haiku-5-5", &[], false), model("gone", "claude-gone-1", &[], false), model("claude-opus-4-1", "claude-opus-4-1", &[], true)] })),
        ("set_model", Some(about)) => {
            (about.model, about.effort) = match request["model"].as_str()? {
                "opus" => ("claude-opus-5-6", Some("high")),
                "haiku" => ("claude-haiku-5-5", None),
                _ => return Some(json!({ "error": "It is not available." })),
            };
            Some(json!({ "model": about.model }))
        }
        ("apply_flag_settings", Some(about)) => {
            about.effort = ["low", "high", "xhigh"].into_iter().find(|effort| request["settings"]["effortLevel"] == *effort);
            Some(json!({}))
        }
        _ => None,
    }
}

/// The program at `at` of `started`, once it is there.
#[track_caller]
fn once_started<T: Clone>(started: &Mutex<Vec<T>>, at: usize) -> T {
    let asked: std::time::Instant = std::time::Instant::now();
    loop {
        let started: Vec<T> = started.lock().unwrap().clone();
        if let Some(program) = started.get(at) {
            return program.clone();
        }
        assert!(asked.elapsed() < std::time::Duration::from_secs(20), "{} of {at} + 1 started", started.len());
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

impl StandIn {
    fn delete(&self, place: &Path, is_for_good: bool) -> Result<(), String> {
        let why: String = self.no_delete.lock().unwrap().clone();
        if !why.is_empty() {
            return Err(why);
        }
        storvald::file_names::delete_for_good(place)?;
        self.deleted.lock().unwrap().push((place.file_name().unwrap().to_string_lossy().into_owned(), is_for_good));
        Ok(())
    }
}

impl Programs for StandIn {
    fn claude(&self) -> Option<PathBuf> {
        self.has_claude.then(|| PathBuf::from("claude"))
    }

    fn rinko(&self, _places: RinkoPlaces<'_>) -> Option<PathBuf> {
        self.rinko.lock().unwrap().clone()
    }

    fn sessions(&self) -> Result<Vec<LiveSession>, String> {
        if self.has_claude { Ok(self.live.lock().unwrap().clone()) } else { Err("not installed".to_string()) }
    }

    /// No `git` runs: a folder of the name is what makes a repository.
    fn make_repository(&self, folder: &Path) -> Result<(), String> {
        std::fs::create_dir(folder.join(".git")).map_err(|why| why.to_string())
    }

    /// No network: a template of three files.
    fn fetch_folder(&self, _repository: &str, folder: &str, into: &Path) -> Result<(), String> {
        let why_not: String = self.no_template.lock().unwrap().clone();
        if !why_not.is_empty() {
            return Err(why_not);
        }
        let of_rust: &[(&str, &str)] = if folder.contains("turbodot") { &[("Cargo.toml", "[package]\nname = \"my-project\"\n"), ("src/main.rs", "fn main() {}\n")] } else { &[] };
        for (file, text) in [("recipe.md", folder), (".gitignore", "/target/\n"), (".storvald/run.txt", "cargo run\n")].iter().chain(of_rust) {
            let file: PathBuf = into.join(folder).join(file);
            std::fs::create_dir_all(file.parent().unwrap()).map_err(|why| why.to_string())?;
            std::fs::write(file, text).map_err(|why| why.to_string())?;
        }
        Ok(())
    }

    fn follow_path_of_pc(&self) {
        let waits: Option<Receiver<()>> = self.next_look_waits.lock().unwrap().take();
        let _ = waits.map(|waits| waits.recv());
    }

    fn has(&self, needed: Needed) -> bool {
        !self.missing.lock().unwrap().contains(&needed)
    }

    fn get_ready(&self) -> Result<(), String> {
        let _start = self.starts.lock().unwrap();
        let why_not: String = self.not_ready.lock().unwrap().clone();
        if why_not.is_empty() { Ok(()) } else { Err(why_not) }
    }

    fn start_on_console(&self, _key: &str, start: &ProgramStart, size: ConsoleSize, hear: HearConsole) -> Result<Box<dyn Console>, String> {
        let why_not: String = self.no_console.lock().unwrap().clone();
        if !why_not.is_empty() {
            return Err(why_not);
        }
        let mut started = self.started.lock().unwrap();
        let program = ConsoleProgram { start: start.clone(), sizes: Arc::new(Mutex::new(vec![(size.columns, size.lines)])), shows_itself_again: self.shows_consoles_again.load(std::sync::atomic::Ordering::Relaxed), heard: Arc::default(), hear: Arc::new(Mutex::new(Some(hear))) };
        started.push(program.clone());
        Ok(Box::new(StandInConsole { pid: 99 + started.len() as u32, program }))
    }

    fn programs_over(&self, pid: u32) -> Vec<u32> {
        self.over.lock().unwrap().iter().filter(|(under, _)| *under == pid).map(|(_, over)| *over).collect()
    }

    fn has_started_any(&self, pid: u32) -> bool {
        self.at_work.lock().unwrap().contains(&pid)
    }

    fn show_window(&self, pid: u32, _folder: &Path) -> bool {
        let has_window: bool = self.with_window.lock().unwrap().contains(&pid);
        if has_window {
            self.shown.lock().unwrap().push(pid);
        }
        has_window
    }

    /// Each line it gets is kept; with a recording, what Claude Code wrote
    /// after that line then comes.
    fn start_piped(&self, _key: &str, start: ProgramStart, hear: HearProgram) -> Sender<String> {
        let (to_program, lines): (Sender<String>, Receiver<String>) = mpsc::channel();
        let chat = ChatProgram { start, sent: Arc::default(), asked_for_a_name: Arc::default(), picks: Arc::default(), hear: Arc::new(Mutex::new(hear)), is_let_go: Arc::default() };
        self.chats.lock().unwrap().push(chat.clone());
        let mut recorded = self.recorded.lock().unwrap().clone().into_iter().peekable();
        let about_claude: Arc<Mutex<Option<AboutClaude>>> = self.about_claude.clone();
        std::thread::spawn(move || {
            for line in lines {
                let line: Value = serde_json::from_str(&line).expect("Storvald sends JSON");
                // Asked at no cost, and no part of a recording.
                let answer: Option<Value> = match (line["request"]["subtype"].as_str(), *about_claude.lock().unwrap()) {
                    (Some("get_settings"), about) => Some(about.map_or(Value::Null, |about| serde_json::json!({ "applied": { "model": about.model, "effort": about.effort } }))),
                    (Some("get_context_usage"), about) => Some(about.map_or(Value::Null, |about| serde_json::json!({ "totalTokens": about.tokens, "maxTokens": about.room }))),
                    _ => None,
                };
                if let Some(answer) = answer {
                    chat.say(serde_json::json!({ "type": "control_response", "response": { "subtype": if answer.is_null() { "error" } else { "success" }, "request_id": line["request_id"], "response": answer } }));
                    continue;
                }
                // So are its models, and another one that is to answer.
                if let Some(answer) = models_answer(&line["request"], &about_claude) {
                    if line["request"]["subtype"] != "list_models" {
                        chat.picks.lock().unwrap().push(line["request"].clone());
                    }
                    chat.say(serde_json::json!({ "type": "control_response", "response": { "subtype": if answer["error"].is_string() { "error" } else { "success" }, "request_id": line["request_id"], "response": answer, "error": answer["error"] } }));
                    continue;
                }
                // So is a name for the chat, which a test gives it.
                if line["request"]["subtype"] == "generate_session_title" {
                    chat.asked_for_a_name.lock().unwrap().push(line);
                    continue;
                }
                chat.sent.lock().unwrap().push(line);
                recorded.next_if(|(is_sent, _)| *is_sent);
                while let Some((_, said)) = recorded.next_if(|(is_sent, _)| !*is_sent) {
                    chat.say(said);
                }
            }
            chat.is_let_go.store(true, std::sync::atomic::Ordering::Relaxed);
            chat.end("");
        });
        to_program
    }

    fn has_bin(&self, _place: &Path) -> bool {
        !self.has_no_bin.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn put_in_bin(&self, place: &Path) -> Result<(), String> {
        self.delete(place, false)
    }

    fn delete_for_good(&self, place: &Path) -> Result<(), String> {
        self.delete(place, true)
    }

    fn show_in_folder(&self, place: &Path) -> Result<(), String> {
        place.symlink_metadata().map_err(|_| "Cannot show it. It is gone.".to_string())?;
        self.shown_in_folder.lock().unwrap().push(place.to_path_buf());
        Ok(())
    }
}

impl StandIn {
    /// The chat's `claude` started at `at`, once its thread has started it.
    #[track_caller]
    pub fn chat(&self, at: usize) -> ChatProgram {
        once_started(&self.chats, at)
    }

    /// The program in the terminal started at `at`, once its thread has started
    /// it.
    #[track_caller]
    pub fn console(&self, at: usize) -> ConsoleProgram {
        once_started(&self.started, at)
    }

    /// What follows `word` in the call of the program in the terminal started
    /// at `at`.
    pub fn arg_after(&self, at: usize, word: &str) -> Option<String> {
        let args: Vec<String> = self.console(at).start.args;
        args.iter().position(|arg| arg == word).map(|found| args[found + 1].clone())
    }

    pub fn set_live(&self, live: &[(u32, &str, Option<&str>, &str, &Path)]) {
        let runs_in = |pid: &u32| {
            if self.in_vs_code.lock().unwrap().contains(pid) {
                RunsIn::Editor("VS Code".to_string())
            } else if *pid >= 100 {
                RunsIn::Storvald
            } else {
                RunsIn::Terminal
            }
        };
        *self.live.lock().unwrap() = live.iter().map(|(pid, id, name, status, folder)| LiveSession { pid: *pid, folder: folder.to_path_buf(), id: id.to_string(), name: name.map(str::to_string), status: status.to_string(), started_ms: 0, runs_in: runs_in(pid), over: Vec::new() }).collect();
    }
}

/// A project in a repository, in a folder of one test's own, with Storvald's
/// and Claude Code's folders beside it.
pub struct Place {
    pub folder: PathBuf,
    pub data: PathBuf,
    pub claude: PathBuf,
    pub programs: Arc<StandIn>,
    /// What builds Storvald, for a test of its own build. `None`: nothing is
    /// built.
    pub own_program: Option<Arc<dyn OwnProgram>>,
    /// Where new versions come from (`Start::releases`).
    pub releases: Option<Releases>,
}

impl Place {
    /// `name`: this test's own, among all that use this module.
    pub fn new(name: &str, files: &[&str]) -> Place {
        static TESTS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
        let test: String = std::thread::current().name().unwrap_or_default().to_string();
        let first: String = TESTS.lock().unwrap().entry(name.to_string()).or_insert_with(|| test.clone()).clone();
        assert_eq!(first, test, "two tests with the name `{name}` delete each other's folder");
        let all: PathBuf = own_folder(&format!("work_{name}"));
        let place = Place { folder: all.join("Moon Lander"), data: all.join("data"), claude: all.join("claude"), programs: Arc::new(StandIn { has_claude: true, ..StandIn::default() }), own_program: None, releases: None };
        for folder in [&place.folder.join(".git"), &place.data, &place.claude] {
            std::fs::create_dir_all(folder).expect("the folder can be made");
        }
        for file in files {
            std::fs::write(place.folder.join(file), "text").expect("the file can be written");
        }
        place
    }

    /// Storvald started with the project's tab picked, its files read.
    pub fn start(&self) -> Program<AppState> {
        let mut program: Program<AppState> = self.window();
        until(&mut program, |program| !page(program).is_reading());
        program
    }

    /// Storvald's window after its first frame, on the tab that `tabs.json`
    /// has picked: the project's, when a test wrote none.
    pub fn window(&self) -> Program<AppState> {
        if !self.data.join("tabs.json").exists() {
            std::fs::write(self.data.join("tabs.json"), format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?}}}]}}"#, self.folder.display().to_string())).expect("the file can be written");
        }
        let start = Start { data_folder: Some(self.data.clone()), claude_folder: Some(self.claude.clone()), programs: Some(self.programs.clone()), own_program: self.own_program.clone(), releases: self.releases.clone(), ..Start::default() };
        let mut program: Program<AppState> = storvald::program(start).expect("the pages can be shown");
        frame(&mut program);
        program
    }

    /// As `start`, once the first look at the sessions has its answer.
    pub fn start_and_look(&self) -> Program<AppState> {
        let mut program: Program<AppState> = self.start();
        let folder: PathBuf = self.folder.clone();
        until(&mut program, move |program| program.app().settings.projects_set_up.contains(&folder));
        program
    }

    /// Claude Code's file of the conversation `id`, with `lines` in it.
    pub fn keep_conversation(&self, id: &str, lines: &[Value]) {
        let folder: PathBuf = folder_of_project(&self.claude, &self.folder);
        std::fs::create_dir_all(&folder).expect("the folder can be made");
        std::fs::write(folder.join(format!("{id}.jsonl")), lines.iter().map(|line| format!("{line}\n")).collect::<String>()).expect("the file can be written");
    }

    /// Makes a session as an earlier Storvald began one in a terminal: it has
    /// no chat's file, so it goes on in a terminal (`go_on_in_terminal`).
    /// Nothing was said in it. For before the start.
    pub fn begin_in_terminal(&self) {
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let id: String = format!("begun-{}", MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        storvald::sessions::make_session(&self.folder, &storvald::sessions::stamp_now(), "", &id).expect("the folder can be made");
    }

    /// The folders of the sessions Storvald started, in their order.
    pub fn sessions(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.folder.join(".storvald/sessions")).map(|entries| entries.filter_map(Result::ok).filter(|entry| entry.path().is_dir()).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }
}

pub fn frame(program: &mut Program<AppState>) {
    program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0);
}

/// A line of a conversation's file: the person said `words` in VS Code, or
/// Claude did.
pub fn said_elsewhere(by: &str, words: &str, at: &str) -> Value {
    serde_json::json!({ "type": by, "entrypoint": "claude-vscode", "timestamp": at, "message": { "role": by, "content": [{ "type": "text", "text": words }] } })
}

/// Frames until `is_it` says yes.
#[track_caller]
pub fn until(program: &mut Program<AppState>, is_it: impl Fn(&Program<AppState>) -> bool) {
    let started: std::time::Instant = std::time::Instant::now();
    while !is_it(program) {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "it comes; the side pane says {:#?}", side_pane(program));
        std::thread::sleep(std::time::Duration::from_millis(2));
        frame(program);
    }
    frame(program);
}

pub fn page(program: &Program<AppState>) -> &ProjectPage {
    page_of_project(program).expect("the project's page")
}

/// The page of the project whose tab shows. `None`: Home does.
pub fn page_of_project(program: &Program<AppState>) -> Option<&ProjectPage> {
    program.child_page::<ProjectPage>(shown_box(program))
}

pub fn content(program: &Program<AppState>) -> &PageUi {
    program.child_page_ui(shown_box(program)).expect("a page under the tabs")
}

/// The number of the terminal whose tab is picked. `None`: another file's is,
/// or none.
pub fn shown_terminal(program: &Program<AppState>) -> Option<u32> {
    match content(program).picked_tab(PROJECT.panes) {
        Some(project_page::Pane::File(ItemKey::Str(path))) => terminal_of_path(&path),
        _ => None,
    }
}

pub fn rect(program: &Program<AppState>, node: impl NodeName) -> RectEpx {
    content(program).layout().expect("laid out").rect(node)
}

pub fn is_shown(program: &Program<AppState>, node: impl NodeName) -> bool {
    rect(program, node).h > Epx::ZERO
}

/// The tree's page, in the pane "Project" of the project's page under the
/// tabs: its rows, its words, what is open and picked in it.
pub fn tree_ui(program: &Program<AppState>) -> &PageUi {
    program.child_page_ui_in(&[shown_box(program), PROJECT.tree.node()]).expect("the tree's page in the pane \"Project\"")
}

/// Where `node` of the tree's page is in the window.
pub fn tree_rect(program: &Program<AppState>, node: impl NodeName) -> RectEpx {
    tree_ui(program).layout().expect("laid out").rect(node)
}

pub fn is_shown_in_tree(program: &Program<AppState>, node: impl NodeName) -> bool {
    tree_rect(program, node).h > Epx::ZERO
}

/// The rows over Todos as the page has them, two spaces a level, with what
/// a screen reader says after the title: `[VS Code, busy]`.
pub fn side_pane(program: &Program<AppState>) -> Vec<String> {
    page(program).side_rows().iter().take_while(|row| row.key != RowKey::List(List::Todos)).map(|row| format!("{}{}{}", "  ".repeat(usize::from(row.level)), row.title, if row.said().is_empty() { String::new() } else { format!(" [{}]", row.said()) })).collect()
}

/// The sessions, the terminals and what "Earlier" has: the rows under "+ New
/// terminal", "(no name)" for one that says when it started. An "Earlier" with
/// no session is left out.
pub fn working_on(program: &Program<AppState>) -> Vec<String> {
    let mut rows: Vec<String> = side_pane(program).into_iter().skip_while(|row| row != "  + New terminal").skip(1).collect();
    if rows.ends_with(&["  Earlier".to_string(), "    No earlier sessions yet".to_string()]) {
        rows.truncate(rows.len() - 2);
    }
    // `2026-12-18 22:14`.
    let is_time = |text: &str| text.len() == 16 && text.starts_with("20") && text.chars().all(|letter| letter.is_ascii_digit() || matches!(letter, '-' | ' ' | ':'));
    for row in &mut rows {
        let start: usize = row.len() - row.trim_start().len();
        if row.get(start..start + 16).is_some_and(is_time) {
            row.replace_range(start..start + 16, "(no name)");
        }
    }
    rows
}

/// Opens "Earlier", where the sessions that have ended are. It opens by
/// itself while empty, and stays open as one comes in.
pub fn open_earlier(program: &mut Program<AppState>) {
    if !tree_ui(program).is_opened(TREE.lists, &ItemKey::from(&RowKey::earlier())) {
        tap(program, &RowKey::earlier());
    }
}

pub fn tap_at(program: &mut Program<AppState>, at: PointEpx) {
    let t: f64 = program.app().terminals.len() as f64 + program_clock();
    program.touch(Phase::Down, at, t);
    program.touch(Phase::Up, at, t + 0.05);
    frame(program);
    frame(program);
}

/// Makes the pane `pane` of the project whose tab shows `by` wider, by the bar
/// at its right.
pub fn drag_bar_of(program: &mut Program<AppState>, pane: NodeId, by: Epx) {
    let room: RectEpx = rect(program, pane);
    for (phase, x) in [(Phase::Down, room.right()), (Phase::Move, room.right() + by), (Phase::Up, room.right() + by)] {
        program.touch(phase, PointEpx { x, y: room.y + Epx(200.0) }, program_clock());
        frame(program);
    }
    frames(program);
    assert!((rect(program, pane).w - room.w - by).0.abs() < 0.1, "the bar moved: {room:?} {:?}", rect(program, pane));
}

/// A time later than at the call before, in seconds: two taps are no double
/// tap.
pub fn program_clock() -> f64 {
    static TAPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    f64::from(TAPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) * 10.0
}

/// Where the row `key` of the side pane is.
pub fn row_rect(program: &Program<AppState>, key: &RowKey) -> RectEpx {
    let ui: &PageUi = tree_ui(program);
    let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).unwrap_or_else(|| panic!("no row for `{key:?}`: {:#?}", side_pane(program)));
    tree_rect(program, row)
}

/// What moves in the place of an icon under `row` of `ui`, the row of a session
/// or its tab: "busy", "asks". "": the icon shows.
///
/// Red here when two of the three show, or the one that shows stands still.
#[track_caller]
pub fn sign_in(ui: &PageUi, row: NodeId) -> &'static str {
    let shown: Vec<(NodeId, &str)> = ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Image && ui.layout().expect("laid out").rect(*node).w > Epx::ZERO).map(|node| (node, ui.page.str(ui.page.nodes[node.index()].name).rsplit('/').next().unwrap_or_default())).filter(|(_, name)| ["icon", "busy", "asks"].contains(name)).collect();
    let &[(node, shown)] = &shown[..] else { panic!("one of the three: {shown:?}") };
    assert_eq!(ui.runtime.is_picture_moving(node), shown != "icon", "{shown} moves");
    match shown {
        "busy" => "busy",
        "asks" => "asks",
        _ => "",
    }
}

/// What a person sees of the row `key` of the side pane: what moves in the
/// place of its icon (`sign_in`), and the words on it.
#[track_caller]
pub fn seen_on_row(program: &Program<AppState>, key: &RowKey) -> (&'static str, Vec<String>) {
    let ui: &PageUi = tree_ui(program);
    let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).expect("the row shows");
    let words = ui.page.descendants(row).filter(|node| ui.page.nodes[node.index()].kind == Kind::Label && ui.layout().expect("laid out").rect(*node).w > Epx::ZERO).filter_map(|node| ui.text_of(node)).filter(|text| !text.is_empty()).map(str::to_string).collect();
    (sign_in(ui, row), words)
}

/// What a screen reader says for each row of the side pane that it can reach.
pub fn rows_as_heard(program: &Program<AppState>) -> Vec<String> {
    program.access_nodes().into_iter().filter(|(_, node)| node.role == turbodot::gogo::AccessRole::TreeRow).map(|(_, node)| node.name).collect()
}

pub fn tap(program: &mut Program<AppState>, key: &RowKey) {
    let rect: RectEpx = row_rect(program, key);
    assert!(rect.h > Epx::ZERO, "{key:?} shows");
    tap_at(program, PointEpx { x: rect.x + Epx(60.0), y: rect.y + rect.h / 2.0 });
}

pub fn session_key(program: &Program<AppState>, at: usize) -> RowKey {
    page(program).side_rows().iter().filter(|row| matches!(row.key, RowKey::Session(_))).nth(at).expect("a session's row").key.clone()
}

/// Presses the row in "Earlier" of the session begun in a terminal at `at`
/// (`Place::begin_in_terminal`), which goes on in one.
pub fn go_on_in_terminal(place: &Place, program: &mut Program<AppState>, at: usize) {
    open_earlier(program);
    start_session_by(program, &RowKey::EarlierSession(place.sessions()[at].clone()));
}

/// Presses the row `row`, which starts a session.
pub fn start_session_by(program: &mut Program<AppState>, row: &RowKey) {
    tap(program, row);
    frame(program);
    frame(program);
    // A terminal's program starts on a thread.
    until(program, |program| {
        let folder: PathBuf = page(program).folder().to_path_buf();
        program.app().terminals_of(&folder).all(|terminal| terminal.run() != Run::Starts)
    });
}

/// Opens the project in `folder` in a tab of its own, picked, and waits
/// until its files are read; for one that is open, picks its tab.
pub fn show_project(program: &mut Program<AppState>, folder: &Path) {
    let to: PathBuf = folder.to_path_buf();
    assert!(program.with_page(|window: &mut ShellPage, host| {
        host.app.open_project(to.clone()).expect("the settings can be written");
        window.show_project(host, &to);
    }));
    until(program, |program| program.child_page::<ProjectPage>(shown_box(program)).is_some_and(|page| page.folder() == folder && !page.is_reading()));
}

/// Half a second of frames.
pub fn frames(program: &mut Program<AppState>) {
    for _ in 0..30 {
        frame(program);
    }
}

/// The pane with the path `path`, of the project whose tab shows, goes into
/// a window of its own. The tab of the project in `to` is picked, and the
/// window is let go over that project's panes.
pub fn let_go_over(program: &mut Program<AppState>, path: &str, to: &Path) {
    while program.take_windows_ask().is_some() {}
    assert!(program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
        let pane: NodeId = host.ui.row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("the pane");
        assert!(host.ui.move_pane_to_window(pane, SizeEpx::new(400.0, 300.0)).is_some());
    }));
    frames(program);
    let Some(WindowsAsk::OpenPaneWindow { id: held, .. }) = program.take_windows_ask() else { panic!("the program asks for the pane's window") };
    let held: WindowId = held;
    show_project(program, to);
    frames(program);
    let (page_box, panes): (RectEpx, RectEpx) = (program.ui().layout().expect("laid out").rect(shown_box(program)), rect(program, PROJECT.panes));
    let over: PointEpx = PointEpx { x: page_box.x + panes.right() - Epx(30.0), y: page_box.y + panes.center().y };
    assert!(program.show_outside_pane_landing(held, Some(over)), "the panes of the project that shows take it");
    assert!(program.drop_pane_window_outside(held, over));
    frames(program);
}

/// Presses the mouse's middle button on the tab of the project called
/// `name`, which closes it.
pub fn close_project(program: &mut Program<AppState>, name: &str) {
    let shell: &PageUi = program.ui();
    let tab: RectEpx = (0..shell.page.nodes.len()).map(NodeId::from_index).find(|node| shell.text_of(*node) == Some(name)).map(|node| shell.layout().expect("laid out").rect(node)).expect("the project's tab");
    let (at, t): (PointEpx, f64) = (tab.center(), program_clock());
    program.mouse_button(Buttons::MIDDLE, true, at, t, Mods::NONE);
    program.mouse_button(Buttons::MIDDLE, false, at, t + 0.04, Mods::NONE);
    frame(program);
    frame(program);
}
