//! The sessions of Claude Code and the terminals of a project's side pane,
//! run with no window, no `claude` and no terminal: the programs beside
//! Storvald are a stand-in that says what runs and keeps what was started.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use storvald::claude_code::{LiveSession, ProgramStart};
use storvald::programs::Programs;
use storvald::project_page::ProjectPage;
use storvald::session_watch::SessionWatch;
use storvald::side_rows::{List, RowKey};
use storvald::ui::{project_page, shell_page};
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use turbodot::Program;
use turbodot::gogo::{Key, Mods, NodeId, NodeName, Phase, PointEpx, RectEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};

/// Nodes of the window's page.
const SHELL: shell_page::Names = shell_page::NAMES;
/// Nodes of a project's page.
const PROJECT: project_page::Names = project_page::NAMES;

type WhenEnded = Box<dyn FnOnce() + Send>;

/// The programs beside Storvald, as a test says they are.
#[derive(Default)]
struct StandIn {
    has_claude: bool,
    live: Mutex<Vec<LiveSession>>,
    /// What was started, each with the id 100, 101, … in its order.
    started: Mutex<Vec<(ProgramStart, Option<WhenEnded>)>>,
    /// The programs that have a window.
    with_window: Mutex<Vec<u32>>,
    shown: Mutex<Vec<u32>>,
}

impl Programs for StandIn {
    fn claude(&self) -> Option<PathBuf> {
        self.has_claude.then(|| PathBuf::from("claude"))
    }

    fn sessions(&self) -> Result<Vec<LiveSession>, String> {
        if self.has_claude { Ok(self.live.lock().unwrap().clone()) } else { Err("not installed".to_string()) }
    }

    fn open_terminal(&self, start: &ProgramStart, when_ended: WhenEnded) -> Result<u32, String> {
        let mut started = self.started.lock().unwrap();
        started.push((start.clone(), Some(when_ended)));
        let pid: u32 = 99 + started.len() as u32;
        self.with_window.lock().unwrap().push(pid);
        Ok(pid)
    }

    fn show_window(&self, pid: u32) -> bool {
        let has_window: bool = self.with_window.lock().unwrap().contains(&pid);
        if has_window {
            self.shown.lock().unwrap().push(pid);
        }
        has_window
    }
}

impl StandIn {
    fn args(&self, at: usize) -> Vec<String> {
        self.started.lock().unwrap()[at].0.args.clone()
    }

    /// What follows `word` in the call of the program started at `at`.
    fn arg_after(&self, at: usize, word: &str) -> Option<String> {
        let args: Vec<String> = self.args(at);
        args.iter().position(|arg| arg == word).map(|found| args[found + 1].clone())
    }

    /// The program started at `at` ends.
    fn end(&self, at: usize) {
        let when_ended: WhenEnded = self.started.lock().unwrap()[at].1.take().expect("it runs");
        when_ended();
    }

    fn set_live(&self, live: &[(u32, &str, Option<&str>, &str, &Path)]) {
        *self.live.lock().unwrap() = live.iter().map(|(pid, id, name, status, folder)| LiveSession { pid: *pid, folder: folder.to_path_buf(), id: id.to_string(), name: name.map(str::to_string), status: status.to_string(), started_ms: 0 }).collect();
    }
}

/// A project in a repository, in a folder of one test's own, with Storvald's
/// and Claude Code's folders beside it.
struct Place {
    folder: PathBuf,
    data: PathBuf,
    claude: PathBuf,
    programs: Arc<StandIn>,
}

impl Place {
    fn new(name: &str, files: &[&str]) -> Place {
        let all: PathBuf = std::env::temp_dir().join(format!("storvald_work_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&all);
        let place = Place { folder: all.join("Moon Lander"), data: all.join("data"), claude: all.join("claude"), programs: Arc::new(StandIn { has_claude: true, ..StandIn::default() }) };
        for folder in [&place.folder.join(".git"), &place.data, &place.claude] {
            std::fs::create_dir_all(folder).expect("the folder can be made");
        }
        for file in files {
            std::fs::write(place.folder.join(file), "text").expect("the file can be written");
        }
        place
    }

    /// Storvald started with the project's tab picked, its files read.
    fn start(&self) -> Program<AppState> {
        if !self.data.join("tabs.json").exists() {
            std::fs::write(self.data.join("tabs.json"), format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?}}}]}}"#, self.folder.display().to_string())).expect("the file can be written");
        }
        let start = Start { data_folder: Some(self.data.clone()), claude_folder: Some(self.claude.clone()), programs: Some(self.programs.clone()), ..Start::default() };
        let mut program: Program<AppState> = storvald::program(start).expect("the pages can be shown");
        frame(&mut program);
        until(&mut program, |program| !page(program).is_reading());
        program
    }

    /// As `start`, once the first look at the sessions has its answer.
    fn start_and_look(&self) -> Program<AppState> {
        let mut program: Program<AppState> = self.start();
        let folder: PathBuf = self.folder.clone();
        until(&mut program, move |program| program.app().settings.projects_set_up.contains(&folder));
        program
    }

    /// The folders of the sessions Storvald started, in their order.
    fn sessions(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.folder.join(".storvald/sessions")).map(|entries| entries.filter_map(Result::ok).filter(|entry| entry.path().is_dir()).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }
}

fn frame(program: &mut Program<AppState>) {
    program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0);
}

/// Frames until `is_it` says yes.
fn until(program: &mut Program<AppState>, is_it: impl Fn(&Program<AppState>) -> bool) {
    let started: std::time::Instant = std::time::Instant::now();
    while !is_it(program) {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "it comes; the side pane says {:#?}", side_pane(program));
        std::thread::sleep(std::time::Duration::from_millis(2));
        frame(program);
    }
    frame(program);
}

fn page(program: &Program<AppState>) -> &ProjectPage {
    program.child_page::<ProjectPage>(SHELL.content).expect("the project's page")
}

fn content(program: &Program<AppState>) -> &PageUi {
    program.child_page_ui(SHELL.content).expect("a page under the tabs")
}

fn rect(program: &Program<AppState>, node: impl NodeName) -> RectEpx {
    content(program).layout().expect("laid out").rect(node)
}

fn is_shown(program: &Program<AppState>, node: impl NodeName) -> bool {
    rect(program, node).h > Epx::ZERO
}

/// The rows over Todos as the page has them, two spaces a level, with their
/// status.
fn side_pane(program: &Program<AppState>) -> Vec<String> {
    page(program).side_rows().iter().take_while(|row| row.key != RowKey::List(List::Todos)).map(|row| format!("{}{}{}", "  ".repeat(usize::from(row.level)), row.title, if row.status.is_empty() { String::new() } else { format!(" [{}]", row.status) })).collect()
}

/// The sessions and what "Earlier" has: the rows under "+ New session".
fn working_on(program: &Program<AppState>) -> Vec<String> {
    side_pane(program).into_iter().skip(2).take_while(|row| row != "Terminals").collect()
}

fn tap_at(program: &mut Program<AppState>, at: PointEpx) {
    let t: f64 = program.app().terminals.len() as f64 + program_clock();
    program.touch(Phase::Down, at, t);
    program.touch(Phase::Up, at, t + 0.05);
    frame(program);
    frame(program);
}

/// A time later than at the call before, in seconds: two taps are no double
/// tap.
fn program_clock() -> f64 {
    static TAPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    f64::from(TAPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) * 10.0
}

fn tap(program: &mut Program<AppState>, key: &RowKey) {
    let ui: &PageUi = content(program);
    let row: NodeId = ui.rows(PROJECT.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).unwrap_or_else(|| panic!("no row for `{key:?}`: {:#?}", side_pane(program)));
    let rect: RectEpx = rect(program, row);
    assert!(rect.h > Epx::ZERO, "{key:?} shows");
    tap_at(program, PointEpx { x: rect.x + Epx(60.0), y: rect.y + rect.h / 2.0 });
}

fn session_key(program: &Program<AppState>, at: usize) -> RowKey {
    page(program).side_rows().iter().filter(|row| matches!(row.key, RowKey::Session(_))).nth(at).expect("a session's row").key.clone()
}

/// Presses "+ New session", types `name` and presses Enter.
fn start_session(program: &mut Program<AppState>, name: &str) {
    tap(program, &RowKey::NewSession);
    assert!(is_shown(program, PROJECT.new_session), "the box for the name");
    for letter in name.chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    program.key(Key::Enter, Mods::NONE);
    frame(program);
    frame(program);
    assert!(!is_shown(program, PROJECT.new_session), "the box is gone");
}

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
    assert_eq!(side_pane(&program), ["Working on", "  + New session", "Terminals", "  + New terminal"]);

    tap(&mut program, &RowKey::NewSession);
    assert!(is_shown(&program, PROJECT.new_session));
    assert!(program.back(), "Esc closes the box");
    frame(&mut program);
    assert!(!is_shown(&program, PROJECT.new_session) && place.programs.started.lock().unwrap().is_empty());

    start_session(&mut program, "Boss fight");
    let id: String = place.programs.arg_after(0, "--session-id").expect("a new conversation");
    assert_eq!(place.programs.arg_after(0, "--name").as_deref(), Some("Boss fight"));
    assert_eq!(place.programs.started.lock().unwrap()[0].0.folder.file_name(), place.folder.file_name(), "in the project's folder");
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
    tap(&mut program, &row);
    assert_eq!(*place.programs.shown.lock().unwrap(), [100], "its window comes to the front");

    // Its program ends: Claude Code may list it for a moment more.
    place.programs.end(0);
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Boss fight"]);
    place.programs.set_live(&[]);
    tap(&mut program, &RowKey::Group("working/earlier".to_string()));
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
    place.programs.end(0);
    place.programs.set_live(&[]);
    program.quitting();

    let mut again: Program<AppState> = place.start();
    assert_eq!(working_on(&again), ["  Earlier", "    Fix the menu"], "before Claude Code is asked");
    tap(&mut again, &RowKey::Group("working/earlier".to_string()));
    tap(&mut again, &RowKey::EarlierSession(place.sessions()[0].clone()));
    assert_eq!(place.programs.arg_after(1, "--resume").as_deref(), Some("after-clear"));
}

/// Sessions started elsewhere are listed when they work in the project or in
/// a folder under it. One with no window of its own says so.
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

/// A terminal opens in the project's folder, has a row, comes to the front
/// at a press, and its row goes when its program ends.
#[test]
fn a_terminal_is_listed_until_it_ends() {
    let place: Place = Place::new("terminal", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    tap(&mut program, &RowKey::List(List::Terminals));
    tap(&mut program, &RowKey::NewTerminal);
    let of_terminals = |program: &Program<AppState>| -> Vec<String> { side_pane(program).into_iter().skip_while(|row| row != "Terminals").skip(2).collect() };
    let [row] = of_terminals(&program).try_into().expect("one terminal");
    assert!(row.contains(":") && working_on(&program).is_empty(), "with the time it was opened, and no session: {row}");
    assert_eq!(place.programs.started.lock().unwrap()[0].0.folder.file_name(), place.folder.file_name());
    tap(&mut program, &RowKey::Terminal(100));
    assert_eq!(*place.programs.shown.lock().unwrap(), [100]);
    place.programs.end(0);
    until(&mut program, |program| of_terminals(program).is_empty());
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
    start_session(&mut program, "boss");
    assert!(content(&program).text_of(PROJECT.notice).is_some_and(|words| words.contains("not installed")));
    assert!(working_on(&program).is_empty() && place.sessions().is_empty() && !place.folder.join(".gitignore").exists());
}

/// The window is woken for a list that changed, not for one that is the
/// same: a page at rest draws no frame.
#[test]
fn a_change_wakes_the_window() {
    let folder: PathBuf = std::env::temp_dir().join("storvald_watched");
    let programs: Arc<StandIn> = Arc::new(StandIn { has_claude: true, ..StandIn::default() });
    programs.set_live(&[(1, "a", None, "busy", &folder)]);
    let (woken, wakes) = std::sync::mpsc::channel();
    let watch: SessionWatch = SessionWatch::start(programs.clone(), folder.clone(), Some(Arc::new(move || woken.send(()).expect("the test waits"))));
    let wait = |seconds: u64| wakes.recv_timeout(std::time::Duration::from_secs(seconds));
    assert!(wait(20).is_ok(), "the first list");
    assert_eq!(watch.take().map(|live| live.len()), Some(1));
    assert!(wait(3).is_err() && watch.take().is_none(), "looked again, and nothing new");
    programs.set_live(&[(1, "a", None, "idle", &folder)]);
    assert!(wait(20).is_ok());
    assert_eq!(watch.take().expect("a new list")[0].status, "idle");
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
