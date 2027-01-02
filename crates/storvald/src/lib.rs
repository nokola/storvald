//! Storvald: an AI-first creative environment for games and apps.
//!
//! Storvald is in development (<https://github.com/nokola/storvald>). This
//! version is one program, the `storvald` command. Its window has a
//! strip of tabs: Home, and a tab for each open project. Two more pages
//! open over it: the settings, and what this version is.
//!
//! - [`shell_page`]: the window's page, the tabs and the picked tab's
//!   page under them (`ui/shell_page.gogo`).
//! - [`home_page`]: the first tab's page, a menu over stars
//!   (`ui/home_page.gogo`).
//! - [`new_project`]: a new game or app, which Claude makes from a template;
//!   [`new_project_page`]: its page (`ui/new_project_page.gogo`);
//!   [`template`]: the template, from GitHub.
//! - [`project_page`]: a project's page (`ui/project_page.gogo`).
//! - [`run_command`]: the command that runs a project, for its button "Run".
//! - [`live_run`]: a project's program that changes while it runs, for the
//!   line "Run live" of its tree ([`live_line`]); [`live_page`]: its pane
//!   (`ui/live_page.gogo`); [`live_program`]: which program that is, and what
//!   runs it; [`rinko_pipes`]: the pipes to that; [`quiet_build`]: what it
//!   needs, built before anyone waits for it.
//! - [`live_tests`]: the project's tests beside it, and [`live_tests_page`]:
//!   their list under it (`ui/live_tests_page.gogo`).
//! - [`file_page`]: an open file in it (`ui/file_page.gogo`).
//! - [`skills`]: the skills Storvald carries, read from the `SKILL.md`
//!   files under `system/skills/` when the program is built.
//! - [`crash_page`]: why Storvald crashed last time (`ui/crash_page.gogo`).
//! - [`settings_page`]: the page of the settings (`ui/settings_page.gogo`).
//! - [`about_page`]: the page that says what this version is
//!   (`ui/about_page.gogo`).
//! - [`settings_window_page`]: the Settings window's title bar, with those two
//!   pages under it (`ui/settings_window_page.gogo`).
//! - [`settings`]: what is kept between runs: the recent projects, the
//!   sides of the switches.
//! - [`open_tabs`]: the tabs and how each project's page was left, kept
//!   between runs too.
//! - [`kept_typing`]: what was typed into files and is not saved, kept for
//!   the next start.
//! - [`kept_terminals`]: the terminals that were open, and their last lines,
//!   kept for the next start.
//! - [`project_files`]: what lies in a project's folder, read on a
//!   thread.
//! - [`ai_files`]: the rules, the memory and the skills an AI agent reads
//!   there.
//! - [`side_rows`]: the rows of a project page's side pane.
//! - [`gogo_names`]: where the names in a `.gogo` file lead.
//! - [`claude_code`]: Claude Code's sessions, and how one is started.
//! - [`agent`]: an AI agent at work in a chat, behind one trait; Claude Code
//!   is the one there is.
//! - [`chat`]: one chat inside Storvald, kept in its session's folder;
//!   [`chat_text`]: what it says, as Markdown; [`chat_page`]: its page
//!   (`ui/chat_page.gogo`); [`command_effects`]: what plays there beside a
//!   command that runs.
//! - [`conversations`]: the conversations Claude Code keeps of a project,
//!   held in Storvald or elsewhere.
//! - [`programs`]: the programs beside Storvald's window, `claude` and
//!   those in a terminal, behind one trait.
//! - [`terminal`]: a terminal, with a program on a console of its own;
//!   [`terminal_keys`]: what the program hears of the keys and the mouse;
//!   [`terminal_page`]: its page (`ui/terminal_page.gogo`).
//! - [`at_work`]: what ends when the window closes now.
//! - [`key_folder`]: where the person keeps the signing keys of their programs.
//! - [`keeper`]: the process that runs the programs of terminals and chats,
//!   so they outlive a restart; [`keeper_link`]: the window's side of it.
//! - [`remote_control`]: a chat that a phone reaches is reached again after the
//!   next start.
//! - [`zoom_parts`]: the parts with a zoom of their own: text, the tree, tabs.
//! - [`own_build`]: Storvald builds itself, with its own sources open as a
//!   project; [`update`]: a new version, from GitHub or from that build,
//!   takes the running program's place; [`what_changed_page`] says what is new
//!   in one.
//! - [`session_watch`]: follows the sessions that run, on a thread.
//! - [`sessions`]: the sessions Storvald started, kept in the project.
//! - [`offer`]: a rule, a fact or a skill of the person's own, offered to
//!   the set a later version carries.
//! - [`project_setup`], [`system_set`]: what Storvald writes for Claude
//!   Code, once in a project and for every project.
//! - [`call`]: what a call of the command asks for.
//!
//! Pages run on TurboDot: [`program`] makes them with no window, the
//! command shows that program in one.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use turbodot::inside::GuestEnd;
use turbodot::{AppHost, IntoPage, Program, Waker, WheelStep, ZoomPart};

pub mod about_page;
pub mod agent;
pub mod ai_files;
pub mod at_work;
pub mod call;
mod cannot;
pub mod chat;
pub mod chat_page;
pub mod chat_pictures;
pub mod chat_text;
pub mod claude_anims;
pub mod claude_code;
mod code_fences;
mod code_previews;
pub mod command_effects;
pub mod conversations;
pub mod crash_page;
pub mod create_page;
pub mod cut_text;
pub mod file_names;
pub mod file_page;
pub mod docs_search;
mod end_in_view;
pub mod find_in_files;
mod find_key;
pub mod go_to_page;
pub mod gogo_docs;
pub mod gogo_names;
pub mod home_page;
pub mod keeper;
pub mod keeper_link;
pub mod kept_terminals;
pub mod key_folder;
pub mod kept_typing;
pub mod known_models;
pub mod live_line;
pub mod live_page;
mod live_pick;
pub mod live_program;
pub mod live_run;
pub mod live_tests;
pub mod live_tests_page;
pub mod live_words;
pub mod merge;
mod message_text;
pub mod needed;
pub mod new_project;
pub mod new_project_page;
pub mod offer;
mod open_task;
pub mod open_tabs;
pub mod own_build;
#[cfg(test)]
#[path = "../tests/place/own_folder.rs"]
mod own_folder;
pub mod file_icons;
pub mod page_commands;
pub mod pane_kind;
mod pick_tool;
pub mod preview_page;
pub mod programs;
pub mod remote_control;
pub mod rinko_pipes;
pub mod run_code;
pub mod run_command;
pub mod rust_handlers;
pub mod project_files;
pub mod project_mark;
pub mod project_page;
pub mod project_setup;
pub mod project_tree_page;
pub mod quiet_build;
mod random;
pub mod session_watch;
mod screen_size;
mod seconds_ticker;
pub mod sessions;
pub mod settings;
pub mod settings_page;
pub mod settings_window_page;
pub mod shell_page;
pub mod side_rows;
pub mod skills;
pub mod show_in_folder;
pub mod steps;
mod steps_sheet;
mod strip_widths;
pub mod system_set;
pub mod template;
pub mod terminal;
mod terminal_draw;
pub mod terminal_keys;
mod terminal_lines;
pub mod terminal_page;
mod terminal_signs;
pub mod text_file;
pub mod tracker;
pub mod typed_gogo;
pub mod update;
pub mod what_changed_page;
pub mod zoom_parts;

turbodot::built_pages!();

use chat::{Chat, ChatStart};
use claude_code::{Conversation, ProgramStart, RunsIn, session_in_chat, session_in_terminal};
use keeper_link::{KeeperStart, KeptPrograms};
use kept_terminals::{KeptText, OpenTerminal};
use kept_typing::KeptTyping;
use known_models::{KnownModels, Picked};
use live_program::{LiveProgram, LivePrograms, RinkoPlaces, no_rinko};
use live_run::LiveRun;
use needed::{Missing, Needed};
use open_tabs::{OpenProject, OpenTabs};
use own_build::OwnBuild;
use programs::{Programs, shell_in};
use quiet_build::QuietBuild;
use run_code::Shell;
use sessions::{Session, chat_path, sessions_of, stamp_now, write_settings};
use settings::{Settings, UpdatesFrom, write_whole};
use shell_page::ShellPage;
use system_set::{write_plugin, write_rules};
use terminal::{Begin, Terminal};
use turbodot::gogo::{CodeBlock, EventKind, SizeEpx};
use typed_gogo::{Texts, TypedGogo};
use turbodot::updates::{self, Release, ReleasePart, RunningProgram, UpdateCheck};
use update::{OwnProgram, Releases, RulesAndSkills};

/// The window's title, and the name of the folder TurboDot keeps this
/// program's files in.
pub const TITLE: &str = "Storvald";

/// Size window opens at, in epx.
pub const WINDOW_SIZE_EPX: SizeEpx = SizeEpx::new(1100.0, 720.0);

/// What an action that needs Claude Code says on a PC that has none.
pub const NO_CLAUDE_NOTE: &str = "Claude Code is not installed.";

/// How long after the last turn of the wheel a zoom level is written.
const ZOOM_KEPT_AFTER_SEC: f32 = 0.3;

/// Two presses within this time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// Where a session of Claude Code shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShownIn {
    /// A chat.
    Chat,
    /// A terminal, with Claude Code's own screens.
    Terminal,
}

/// An open file with changes that are not on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsavedFile {
    /// The folder of the project it is open in.
    pub project: PathBuf,
    /// Its path, as the project's page has it (`file_page::FilePage::new`).
    pub path: String,
}

/// Chats that a thread found, by their project's folder and their session's,
/// until the window's next frame.
type FoundChats = Arc<Mutex<Vec<(PathBuf, String)>>>;

/// Program-wide state, reached by every page.
pub struct AppState {
    /// What is kept between runs: the recent projects, the music
    /// switch's side.
    pub settings: Settings,
    /// How long until a zoom level that changed is written (`set_zoom`).
    /// `None`: the settings' file has them all.
    zoom_written_in_sec: Option<f32>,
    /// The window's tabs, and how each project's page was left.
    ///
    /// Gotcha: a project's page writes how it is here when another tab is
    /// picked, when the window loses the keyboard and when it closes, not
    /// at each scroll.
    pub tabs: OpenTabs,
    /// Folder the files of both are in. `None`: kept nowhere, as in a
    /// test.
    pub data_folder: Option<PathBuf>,
    /// The person's own rules, memory and skills, for every project
    /// (`~/.claude`). `None`: not looked at, as in a test.
    pub claude_folder: Option<PathBuf>,
    /// The models Claude Code offers, for every chat.
    pub models: Arc<KnownModels>,
    /// The programs beside Storvald's window. `None`: there are none, as in
    /// a test; a project's page then has no "Working on".
    pub programs: Option<Arc<dyn Programs>>,
    /// `Start::longest_wait`.
    pub longest_wait: Option<Duration>,
    /// Wakes the window, for the threads no page has.
    pub waker: Waker,
    /// The terminals of every project: those that run, and those whose pane
    /// still says why they ended.
    ///
    /// Needed here, not in a terminal's page: one at work goes on while its
    /// tab is closed.
    pub terminals: Vec<Arc<Terminal>>,
    /// The number of the next one.
    next_terminal: u32,
    /// When "Run" over a block of commands was pressed last, and the terminal
    /// that got them.
    ran_code: Option<(Instant, u32)>,
    /// The chats that were opened, of every project.
    ///
    /// Needed here, not in a chat's page: one goes on while its tab is
    /// closed, until Claude's turn is over.
    pub chats: Vec<Arc<Chat>>,
    /// The programs that run live, one a project (`live_run`).
    ///
    /// Needed here, not in a program's page: it goes on while another
    /// project's tab is in front.
    live_runs: Vec<Rc<RefCell<LiveRun>>>,
    /// Those whose pane was closed and that may still save, each with its
    /// project's folder: the next run of the project waits for it.
    ending_apps: Vec<(PathBuf, GuestEnd)>,
    /// What builds the crates of a project ahead of its first live run.
    quiet_build: Option<QuietBuild>,
    /// The open projects whose crates were built ahead since they were opened,
    /// or are now: a build that failed is not tried at each frame.
    built_ahead: Vec<PathBuf>,
    /// `Start::own_rinko`.
    own_rinko: Option<PathBuf>,
    /// The open files with changes that are not on the disk, of every project.
    /// Each file's page puts its own here and takes it out.
    ///
    /// Needed here for the tabs' dots, and for a project's tab and the window,
    /// which stay open over one that cannot be saved or kept.
    pub unsaved_files: Vec<UnsavedFile>,
    /// What was typed in them, and in files of an earlier run whose pages were
    /// not made yet.
    pub kept_typing: KeptTyping,
    /// What those of them say that are `.gogo` files, for the pages made from
    /// them. Each file's page tells it.
    pub typed_gogo: TypedGogo,
    /// Counts changes the person typed in a file's text, of any kind of file.
    ///
    /// Needed by Pick of a program that runs live (`LivePage::follow_ctrl`): Ctrl
    /// held right after typing is for a key (Ctrl+S), so Pick waits a moment.
    pub file_typing_count: u64,
    /// The tabs as their file holds them.
    written_tabs: OpenTabs,
    /// What builds Storvald and puts a new program in its place. `None`: this
    /// program never builds itself, as in a test, or one opened beside.
    pub own_program: Option<Arc<dyn OwnProgram>>,
    /// The folder of Storvald's own sources while they are open as a project,
    /// the first of them when there are more.
    pub own_sources: Option<PathBuf>,
    /// The same, found on a thread (`look_for_own_sources`), until the
    /// window's page follows it.
    found_own_sources: Arc<Mutex<Option<PathBuf>>>,
    /// Storvald's own build of them, with "Local build" picked.
    pub own_build: Option<Arc<OwnBuild>>,
    /// `Start::releases`.
    releases: Option<Releases>,
    /// The look for a new version on GitHub, once the window shows, with
    /// "Stable" or "Pre-release" picked.
    pub update_check: Option<Arc<UpdateCheck>>,
    /// One of these came or went: the pages say anew what they have.
    pub is_update_look_stale: bool,
    /// The programs Storvald needs on the PC that the last look did not find.
    /// None is missing until the first look ended.
    pub missing: Missing,
    /// The same, found on a thread (`look_for_needed`), until the window's page
    /// takes it (`follow_needed`). Each look has one of its own: an earlier one
    /// that ends later says nothing.
    found_missing: Arc<Mutex<Option<Missing>>>,
    /// The chats whose agents an earlier window left running in a keeper, by
    /// their project's folder and their session's: found on a thread
    /// (`go_on_with_kept_programs`), heard again at the next frame.
    kept_chats: FoundChats,
    /// The chats in which the person left Remote Control on: found on a thread
    /// (`look_for_remote_chats`), and turned on again at the next frame.
    /// `None`: the window shows nothing yet.
    remote_chats: Option<FoundChats>,
    /// A project that was just made, by its folder, and what its first session
    /// is told, until its page starts that session.
    pub first_message: Option<(PathBuf, String)>,
    /// What the crash that ended the last run left (`turbodot::take_crash_note`).
    /// `None`: it did not crash.
    pub crash_note: Option<String>,
    /// What the pages of projects' trees noted for the pages of their projects
    /// since the last frame began (`project_tree_page`).
    pub(crate) tree_notes: Vec<project_tree_page::TreeNote>,
    /// Panes that were guests in another project's page and closed there
    /// while the page of their own project could not be told: that project's
    /// folder, and the pane's path there
    /// (`project_page::hand_on_closed_guests`).
    pub(crate) closed_guests: Vec<(PathBuf, String)>,
}

impl turbodot::App for AppState {
    /// Hands the pages of the projects what their trees noted, before any
    /// page's own `frame` and before the pages are laid out: a press on a
    /// row shows what it opened in the frame that follows it. Then has a
    /// project's page work on whose tab is not picked while a pane of it
    /// shows (`project_page::work_on_unseen`).
    fn frame(host: &mut AppHost<'_, AppState>, _dt_sec: f32) {
        project_page::hand_on_closed_guests(host);
        project_tree_page::hand_on_tree_notes(host);
        project_page::work_on_unseen(host);
    }

    /// The window lost the keyboard: how everything was left is written.
    ///
    /// Needed beside `quitting`: a program that is ended by the system's
    /// own end, or by force, gets no other call.
    fn focus_lost(host: &mut AppHost<'_, AppState>) {
        host.app.write_tabs();
        host.app.keep_terminals();
    }

    fn quitting(host: &mut AppHost<'_, AppState>) {
        host.app.write_tabs();
        host.app.write_zoom_in_time(f32::INFINITY);
        host.app.keep_terminals();
        // The pages handed over what is not saved.
        host.app.kept_typing.settle();
        host.app.live_runs.iter().for_each(|run| _ = run.borrow_mut().end());
        // One that runs live may start again, for a change or because the
        // person asked: it finds its programs then, as after an update. Else
        // its keeper ends them in a minute.
        let do_programs_end: bool = !updates::is_restart_asked() && turbodot::live_data_dir().is_none();
        host.app.chats.iter().for_each(|chat| chat.quit(do_programs_end));
        if let Some(programs) = &host.app.programs {
            programs.leave(do_programs_end);
        }
    }
}

impl AppState {
    /// How long a page that is made waits for what it shows: `usual`, or what
    /// a test asked for (`Start::longest_wait`).
    pub(crate) fn longest_wait_for(&self, usual: Duration) -> Duration {
        self.longest_wait.unwrap_or(usual)
    }

    /// The files of the project in `folder` with changes that are not on the
    /// disk: the open ones, then those of an earlier run whose pages were not
    /// made yet.
    pub fn unsaved_in<'a>(&'a self, folder: &'a Path) -> impl Iterator<Item = &'a str> {
        let waiting = self.kept_typing.files().iter().filter(|file| !self.unsaved_files.contains(file));
        self.unsaved_files.iter().chain(waiting).filter(move |file| file.project == folder).map(|file| file.path.as_str())
    }

    /// Line with this version and count of skills carried.
    pub fn carried_line(&self) -> String {
        let count: usize = system_set::SETS.skills().len();
        format!("storvald {} carries {count} {}", env!("CARGO_PKG_VERSION"), if count == 1 { "skill" } else { "skills" })
    }

    /// Puts `folder` first among the recent projects, lists it among
    /// the open ones (once: a project has one tab), and writes the
    /// settings.
    ///
    /// Returns why the settings could not be written. The lists in
    /// memory are changed either way.
    pub fn open_project(&mut self, folder: PathBuf) -> Result<(), String> {
        self.list_as_open(&folder);
        self.settings.note_opened(folder);
        self.write_settings()
    }

    /// Lists `folder` among the open projects, once. One that was closed is as
    /// its page was left (`OpenTabs::open`).
    pub fn list_as_open(&mut self, folder: &Path) {
        if self.tabs.open(folder) {
            self.look_for_remote_chats(vec![folder.to_path_buf()]);
        }
        self.write_tabs();
        self.look_for_own_sources();
    }

    /// Takes `folder` off the recent projects, and writes the settings. Nothing
    /// of it is deleted, and a tab it has stays (`ShellPage::close_project`).
    ///
    /// Returns why the settings could not be written. The list in memory is
    /// changed either way.
    pub fn forget_recent_project(&mut self, folder: &Path) -> Result<(), String> {
        self.settings.forget_recent(folder);
        self.write_settings()
    }

    /// Puts `folder` back among the recent projects at `place`
    /// (`Settings::put_back_recent`), and writes the settings.
    ///
    /// Returns why the settings could not be written. The list in memory is
    /// changed either way.
    pub fn put_back_recent_project(&mut self, folder: PathBuf, place: usize) -> Result<(), String> {
        self.settings.put_back_recent(folder, place);
        self.write_settings()
    }

    /// Takes `folder` out of the open projects: its tab closes. It
    /// stays among the recent ones, and how its page was left is kept for
    /// the next time it is opened (`OpenTabs::close`). Its chats go on until Claude's turn in
    /// them is over, and those with Remote Control on after that too.
    pub fn close_project(&mut self, folder: &Path) {
        for chat in self.chats_of(folder) {
            chat.set_has_page(false);
        }
        self.end_live_run(folder);
        self.forget_quiet_build(folder);
        self.tabs.close(folder);
        self.write_tabs();
        if self.own_sources.as_deref() == Some(folder) {
            self.own_sources = None;
            self.follow_local_build();
            // The person may have cloned them twice.
            self.look_for_own_sources();
        }
    }

    /// The terminals of the project in `folder` that run, or start once their
    /// pane shows.
    pub fn terminals_of<'a>(&'a self, folder: &'a Path) -> impl Iterator<Item = &'a Arc<Terminal>> {
        self.terminals.iter().filter(move |terminal| terminal.project == folder && !terminal.has_ended())
    }

    /// Makes a terminal in the project in `project`, which begins with `begin`
    /// once a pane shows it. `title`: what its row says; `session`: the
    /// folder's name of the session it is for.
    pub fn open_terminal(&mut self, project: &Path, begin: Begin, title: &str, session: Option<String>) -> Arc<Terminal> {
        let stamp: String = stamp_now();
        let opened: String = format!("{}:{}", &stamp[11..13], &stamp[13..15]);
        let open: OpenTerminal = OpenTerminal { id: self.next_terminal, title: title.to_string(), opened, session };
        let terminal: Arc<Terminal> = Terminal::new(project.to_path_buf(), open, begin);
        self.next_terminal += 1;
        self.terminals.push(terminal.clone());
        terminal
    }

    /// Types the commands of the block `code` of a chat into a terminal of the
    /// project in `project`, in its folder (`run_code::what_to_type`): the one
    /// that did this before, when nothing runs in it, else a new one.
    ///
    /// Gotcha: the second press of a double click types nothing, or the
    /// commands would run twice.
    ///
    /// Returns its number; `None` when the block has nothing to run.
    pub fn run_code(&mut self, project: &Path, code: &CodeBlock) -> Option<u32> {
        if let Some((_, terminal)) = self.ran_code.filter(|(at, id)| at.elapsed() < DOUBLE_CLICK && self.terminals_of(project).any(|terminal| terminal.id == *id)) {
            return Some(terminal);
        }
        let start: ProgramStart = shell_in(project);
        let shell: Shell = Shell::of(&start.program);
        let has_started_any = |terminal: &Terminal| terminal.pid().zip(self.programs.as_ref()).is_some_and(|(pid, programs)| programs.has_started_any(pid));
        let before: Option<Arc<Terminal>> = self.terminals_of(project).find(|terminal| terminal.title == run_code::TITLE && terminal.session.is_none() && !has_started_any(terminal)).cloned();
        let may_be_elsewhere: bool = before.as_ref().is_some_and(|terminal| terminal.may_have_left_folder());
        let commands: String = run_code::what_to_type(&code.text, shell, may_be_elsewhere.then_some(&*start.folder))?;
        let terminal: Arc<Terminal> = before.unwrap_or_else(|| self.open_terminal(project, Begin::with(start), run_code::TITLE, None));
        terminal.type_commands(&commands, shell, run_code::leaves_folder(&code.text));
        self.ran_code = Some((Instant::now(), terminal.id));
        Some(terminal.id)
    }

    /// Brings back the terminals that were open as Storvald was closed. None of
    /// them begins, and no file of theirs is read, before a pane shows it.
    fn bring_terminals_back(&mut self) {
        if self.programs.is_none() {
            return;
        }
        for project in &self.tabs.projects {
            for open in &project.terminals {
                let folder: PathBuf = project.folder.clone();
                let begin: Begin = match open.session.clone() {
                    Some(session) => {
                        let starter: ClaudeStarter = self.claude_starter();
                        Begin::finding(move || starter.start_in_terminal(&folder, &session))
                    }
                    None => Begin::finding(move || Ok(shell_in(&folder))),
                };
                let kept: Option<KeptText> = self.data_folder.as_deref().map(|data| KeptText::of(data, open.id));
                self.terminals.push(Terminal::new(project.folder.clone(), open.clone(), Begin { is_of_earlier_run: true, kept, ..begin }));
                self.next_terminal = self.next_terminal.max(open.id + 1);
            }
        }
    }

    /// Goes on with the programs an earlier window left running in a keeper
    /// while Storvald restarted: its terminals go on reading what theirs
    /// write, and its chats are heard again at the next frame
    /// (`hear_kept_chats`). Asks on a thread.
    pub fn go_on_with_kept_programs(&self) {
        let Some(programs) = self.programs.clone() else { return };
        let terminals: Vec<Arc<Terminal>> = self.terminals.clone();
        let (waker, kept_chats): (Waker, FoundChats) = (self.waker.clone(), self.kept_chats.clone());
        // An error: the OS has no thread to give, and they start anew when
        // shown.
        let _ = std::thread::Builder::new().name("storvald-kept-programs".to_string()).spawn(move || {
            let kept: Vec<keeper::KeptRun> = programs.kept();
            for terminal in terminals.iter().filter(|terminal| kept.iter().any(|run| run.key == terminal.keeper_key())) {
                terminal.go_on(&programs, &waker);
            }
            let chats: Vec<(PathBuf, String)> = kept.iter().filter_map(|run| run.key.strip_prefix("chat:")?.rsplit_once('|')).map(|(project, session)| (PathBuf::from(project), session.to_string())).collect();
            if !chats.is_empty() {
                kept_chats.lock().unwrap_or_else(PoisonError::into_inner).extend(chats);
                waker.wake();
            }
        });
    }

    /// Hears again the chats a keeper ran on (`go_on_with_kept_programs`), each
    /// on a thread: each reads its file first.
    pub fn hear_kept_chats(&mut self) {
        let Some(programs) = self.programs.clone() else { return };
        let kept: Vec<(PathBuf, String)> = std::mem::take(&mut *self.kept_chats.lock().unwrap_or_else(PoisonError::into_inner));
        for (project, session) in kept {
            let chat: Arc<Chat> = self.chat(&project, &session);
            let programs: Arc<dyn Programs> = programs.clone();
            // An error: the OS has no thread to give, and Claude's turn ends
            // unheard.
            let _ = std::thread::Builder::new().name("storvald-kept-chat".to_string()).spawn(move || chat.reattach(&programs));
        }
    }

    /// Has Remote Control on again in the chats of the open projects where the
    /// person left it on, and from now on in those of a project that is opened.
    ///
    /// Does nothing in a Storvald that runs live (`Start::on_this_pc`). It shows
    /// inside another one, may have the same projects open and ends at each
    /// **Stop**: the person's phone would lose the chats it has with the other.
    pub fn bring_remote_control_back(&mut self) {
        if self.own_program.is_none() {
            return;
        }
        self.remote_chats = Some(FoundChats::default());
        self.look_for_remote_chats(self.tabs.projects.iter().map(|project| project.folder.clone()).collect());
    }

    /// Finds the chats of `projects` in which the person left Remote Control on,
    /// for the next frame (`turn_remote_control_on`). Reads on a thread.
    fn look_for_remote_chats(&self, projects: Vec<PathBuf>) {
        let Some(found) = self.remote_chats.clone() else { return };
        let waker: Waker = self.waker.clone();
        // An error: the OS has no thread to give, and the person turns it on
        // where they need it.
        let _ = std::thread::Builder::new().name("storvald-remote-chats".to_string()).spawn(move || {
            let chats: Vec<(PathBuf, String)> = projects.iter().flat_map(|project| remote_control::left_on_in(project).map(|session| (project.clone(), session))).collect();
            if !chats.is_empty() {
                found.lock().unwrap_or_else(PoisonError::into_inner).extend(chats);
                waker.wake();
            }
        });
    }

    /// Turns Remote Control on in the chats that `look_for_remote_chats` found,
    /// one after another on a thread. Their tabs need not be open.
    pub fn turn_remote_control_on(&mut self) {
        let found: Vec<(PathBuf, String)> = self.remote_chats.iter().flat_map(|found| std::mem::take(&mut *found.lock().unwrap_or_else(PoisonError::into_inner))).collect();
        let Some(programs) = self.programs.clone().filter(|_| !found.is_empty()) else { return };
        let chats: Vec<Arc<Chat>> = found.iter().map(|(project, session)| self.chat(project, session)).collect();
        let starter: ClaudeStarter = self.claude_starter();
        // An error: as `look_for_remote_chats` has it.
        let _ = std::thread::Builder::new().name("storvald-remote-control".to_string()).spawn(move || remote_control::turn_on_again(&chats, &programs, |chat| starter.start_in_chat(chat)));
    }

    /// Writes the last lines of the terminals for the next start, and deletes
    /// those of terminals that are gone.
    fn keep_terminals(&self) {
        let Some(data) = &self.data_folder else { return };
        let open: Vec<u32> = self.tabs.projects.iter().flat_map(|project| &project.terminals).map(|terminal| terminal.id).collect();
        for terminal in self.terminals.iter().filter(|terminal| open.contains(&terminal.id)) {
            KeptText::of(data, terminal.id).keep(terminal);
        }
        kept_terminals::forget_others(data, &open);
    }

    /// The chats of the project in `folder` that were opened.
    pub fn chats_of<'a>(&'a self, folder: &'a Path) -> impl Iterator<Item = &'a Arc<Chat>> {
        self.chats.iter().filter(move |chat| chat.project == folder)
    }

    /// The chat of the session in the folder `session` of the project in
    /// `project`: the one that is kept, else a new one that reads its file.
    pub fn chat(&mut self, project: &Path, session: &str) -> Arc<Chat> {
        if let Some(chat) = self.chats.iter().find(|chat| chat.project == project && chat.session == session) {
            return chat.clone();
        }
        let chat: Arc<Chat> = Chat::new(project, session, project.join(chat_path(session)), self.claude_folder.clone(), self.models.clone(), self.waker.clone());
        self.chats.push(chat.clone());
        chat
    }

    /// The Rinko to run a project with. `None`: there is none.
    fn rinko(&self) -> Option<PathBuf> {
        self.programs.as_ref()?.rinko(RinkoPlaces { this_program: self.own_rinko.as_deref(), own_sources: self.own_sources.as_deref() })
    }

    /// The program of the project in `folder` that runs live.
    pub fn live_run(&self, folder: &Path) -> Option<Rc<RefCell<LiveRun>>> {
        self.live_runs.iter().find(|run| run.borrow().project == folder).cloned()
    }

    /// Has the project in `folder` a live run, one that is asleep if it had none:
    /// its pane is open. `programs`: all the project has to run.
    pub fn open_live_run(&mut self, folder: &Path, programs: &Rc<LivePrograms>) {
        if self.live_run(folder).is_none() {
            self.add_live_run(folder, None);
        }
        self.note_live_programs(folder, programs);
    }

    /// The project in `folder` has these programs now.
    pub(crate) fn note_live_programs(&self, folder: &Path, programs: &Rc<LivePrograms>) {
        if let Some(run) = self.live_run(folder) {
            run.borrow_mut().programs = programs.clone();
        }
    }

    /// Has `program` be the one of the project in `folder` that runs live from now
    /// on.
    ///
    /// Returns why the settings could not be written.
    pub fn pick_program(&mut self, folder: &Path, program: LiveProgram) -> Result<(), String> {
        self.settings.pick_program(folder, program);
        // It builds for the one before.
        self.forget_quiet_build(folder);
        self.write_settings()
    }

    fn add_live_run(&mut self, folder: &Path, program: Option<LiveProgram>) {
        let mut run: LiveRun = LiveRun::new(program, folder, self.waker.clone());
        run.ending = self.ending_apps.extract_if(.., |(project, _)| project == folder).last().map(|(_, end)| end);
        self.live_runs.push(Rc::new(RefCell::new(run)));
    }

    /// Runs `program` of the project in `folder` live, in place of what does so
    /// there now, or in the run that is asleep there. `live_run` has it, and says
    /// when it does not start.
    pub fn start_live_run(&mut self, folder: &Path, program: LiveProgram) {
        if self.settings.note_run_live(folder) && let Err(why) = self.write_settings() {
            log::warn!("{why}");
        }
        // One cargo waits for the other. What a build has done by now stays.
        if let Some(build) = self.quiet_build.take().filter(|build| build.project != folder) {
            self.built_ahead.retain(|built| *built != build.project);
        }
        match self.live_run(folder).filter(|run| run.borrow().is_asleep()) {
            Some(run) => run.borrow_mut().wake(program),
            None => {
                self.end_live_run(folder);
                self.add_live_run(folder, Some(program));
            }
        }
        if self.missing.rust {
            // The person may have installed it since the last look.
            self.look_for_needed(false);
        }
        self.follow_live_runs();
    }

    /// Builds what the project in `folder` needs to run live, unless it was done
    /// since the project was opened. `programs`: all it has to run. A project that
    /// never ran live is left alone: its owner has not asked for any of this. The
    /// project's page calls it at each frame.
    pub(crate) fn build_quietly(&mut self, folder: &Path, programs: &LivePrograms) {
        self.quiet_build.take_if(|build| build.is_over());
        // Without hot reload cargo builds something else, in the project's own
        // folder: only at a press.
        if self.built_ahead.iter().any(|built| built == folder) || !self.settings.projects_run_live.iter().any(|known| known == folder) || !self.settings.has_hot_reload(folder) {
            return;
        }
        if self.quiet_build.is_some() || self.missing.rust || self.live_runs.iter().any(|run| run.borrow().prepares()) {
            return;
        }
        let Some(program) = programs.to_run(self.settings.picked_program(folder)) else { return };
        self.built_ahead.push(folder.to_path_buf());
        let Some(rinko) = self.rinko() else { return };
        // One that runs has them.
        if self.live_run(folder).is_none_or(|run| run.borrow().is_asleep()) {
            self.quiet_build = Some(QuietBuild::start(&rinko, program, folder, self.waker.clone()));
        }
    }

    /// The quiet build of the project in `folder`.
    pub(crate) fn quiet_build(&self, folder: &Path) -> Option<&QuietBuild> {
        self.quiet_build.as_ref().filter(|build| build.project == folder)
    }

    /// Ends the quiet build of the project in `folder`, which is closed.
    fn forget_quiet_build(&mut self, folder: &Path) {
        self.built_ahead.retain(|built| built != folder);
        self.quiet_build.take_if(|build| build.project == folder);
    }

    /// Starts the live runs that wait, once Rust is here, and says in their panes
    /// what they wait for. The window's page calls it at each frame.
    pub(crate) fn follow_live_runs(&mut self) {
        let waiting: Vec<Rc<RefCell<LiveRun>>> = self.live_runs.iter().filter(|run| run.borrow().waits()).cloned().collect();
        if waiting.is_empty() {
            return;
        }
        if self.missing.rust {
            waiting.iter().for_each(|run| run.borrow().waits_for_rust());
            return;
        }
        let Some(rinko) = self.rinko() else {
            waiting.iter().for_each(|run| run.borrow().fail(&no_rinko("run your app live")));
            return;
        };
        let typed: Texts = self.typed_gogo.texts();
        for run in &waiting {
            let mut run = run.borrow_mut();
            let has_hot_reload: bool = self.settings.has_hot_reload(&run.project);
            if run.waits_for_end(!has_hot_reload) {
                continue;
            }
            run.start_with(rinko.clone(), has_hot_reload, self.settings.live.runs_in_own_window);
            typed.iter().for_each(|(file, text)| run.tell_text(file, Some(text)));
        }
    }

    /// The person typed in the `.gogo` file `file`, which says `text` now; `None`:
    /// the disk holds what it says. The pages made from it follow, in their
    /// previews and in the project's program that runs live.
    pub fn note_typed_gogo(&mut self, file: &Path, text: Option<&str>) {
        let before: u64 = self.typed_gogo.changes();
        match text {
            Some(text) => self.typed_gogo.put(file.to_path_buf(), text),
            None => self.typed_gogo.saved(file),
        }
        if self.typed_gogo.changes() != before {
            self.live_runs.iter().for_each(|run| run.borrow().tell_text(file, text));
        }
    }

    /// Has the program of the project in `folder` run with hot reload from now on,
    /// or without. One that runs does so at once.
    ///
    /// Returns why the settings could not be written.
    pub fn set_hot_reload(&mut self, folder: &Path, is_on: bool) -> Result<(), String> {
        self.settings.set_hot_reload(folder, is_on);
        if !is_on {
            self.forget_quiet_build(folder);
        }
        if let Some(run) = self.live_run(folder) {
            run.borrow_mut().change_way();
        }
        self.follow_live_runs();
        self.write_settings()
    }

    /// The file `key` of the project in `folder` was saved, by whomever.
    pub(crate) fn note_saved(&self, folder: &Path, key: &str) {
        if let Some(run) = self.live_run(folder) {
            run.borrow().note_saved(key);
        }
    }

    /// Ends the program of the project in `folder` that runs live.
    pub fn end_live_run(&mut self, folder: &Path) {
        self.ending_apps.retain(|(_, end)| !end.is_over());
        for run in self.live_runs.extract_if(.., |run| run.borrow().project == folder) {
            let end: Option<GuestEnd> = run.borrow_mut().end();
            self.ending_apps.extend(end.map(|end| (folder.to_path_buf(), end)));
        }
    }

    /// What starts `claude`, for a thread to have.
    fn claude_starter(&self) -> ClaudeStarter {
        ClaudeStarter { programs: self.programs.clone(), claude_folder: self.claude_folder.clone(), data_folder: self.data_folder.clone(), own_rinko: self.own_rinko.clone(), own_sources: self.own_sources.clone() }
    }

    /// The programs, when Claude Code is among them.
    ///
    /// Returns that it is not, in words for the person.
    fn programs_with_claude(&self) -> Result<&Arc<dyn Programs>, String> {
        Ok(self.programs.as_ref().filter(|programs| programs.claude().is_some()).ok_or(NO_CLAUDE_NOTE)?)
    }

    /// Makes a terminal with `claude` for `session` of the project in
    /// `project`, on its last conversation. The terminal finds that program
    /// itself, on its thread, and says why when it cannot start.
    ///
    /// Returns that there is no Claude Code, in words for the person.
    pub fn open_session(&mut self, project: &Path, session: &Session) -> Result<Arc<Terminal>, String> {
        self.programs_with_claude()?;
        let (starter, folder, name): (ClaudeStarter, PathBuf, String) = (self.claude_starter(), project.to_path_buf(), session.folder.clone());
        let begin: Begin = Begin::finding(move || starter.start_in_terminal(&folder, &name));
        Ok(self.open_terminal(project, begin, "claude", Some(session.folder.clone())))
    }

    /// Has Claude Code answer in `chat`, when it does not yet: on its
    /// conversation from where it was left, or on a new one when nothing was
    /// said in it before. Returns at once: what goes wrong then, the chat says
    /// (`Chat::start`).
    ///
    /// Returns that there is no Claude Code, in words for the person.
    pub fn start_chat(&self, chat: &Arc<Chat>) -> Result<(), String> {
        if chat.is_running() {
            return Ok(());
        }
        let programs: &Arc<dyn Programs> = self.programs_with_claude()?;
        let starter: ClaudeStarter = self.claude_starter();
        chat.start(programs, move |chat| starter.start_in_chat(chat));
        Ok(())
    }

    /// Keeps that the project in `folder` is set up for Claude Code, and
    /// whether Claude's memory of it stays outside, when that was asked.
    ///
    /// Returns why the settings could not be written.
    pub fn note_set_up(&mut self, folder: &Path, stays_outside: bool) -> Result<(), String> {
        let lists = [(&mut self.settings.projects_set_up, true), (&mut self.settings.memory_stays_outside, stays_outside)];
        for (list, is_noted) in lists {
            if is_noted && !list.iter().any(|known| known == folder) {
                list.push(folder.to_path_buf());
            }
        }
        self.write_settings()
    }

    /// Keeps how a project's page is now, for the next start. Nothing for
    /// a project whose tab is closed.
    pub fn keep_project(&mut self, project: OpenProject) {
        if let Some(kept) = self.tabs.projects.iter_mut().find(|kept| kept.folder == project.folder) {
            *kept = project;
        }
    }

    /// Writes the tabs into their file, when there is one and they are
    /// not what it holds.
    ///
    /// Gotcha: says nothing of a write the OS refuses. Nobody is there to
    /// read it at the close, and the next write tries again.
    fn write_tabs(&mut self) {
        let Some(folder) = &self.data_folder else { return };
        if self.tabs != self.written_tabs && write_whole(&folder.join(open_tabs::FILE_NAME), &self.tabs).is_ok() {
            self.written_tabs = self.tabs.clone();
        }
    }

    /// Keeps the music switch's side and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_music_on(&mut self, is_on: bool) -> Result<(), String> {
        self.settings.is_music_on = is_on;
        self.write_settings()
    }

    /// Keeps the side of the "Entrances" switch over a `.gogo` file's page
    /// and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_preview_entrances(&mut self, plays: bool) -> Result<(), String> {
        self.settings.plays_preview_entrances = plays;
        self.write_settings()
    }

    /// Changes how Storvald looks with `change` (its background, its tabs), and
    /// writes the settings. `ShellPage::show_look` shows it.
    ///
    /// Returns why the settings could not be written.
    pub fn set_look(&mut self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        change(&mut self.settings);
        self.write_settings()
    }

    /// Keeps whether the tabs of open files say their folders, and writes the
    /// settings. Each project's page then shows it
    /// (`ProjectPage::show_folder_names`).
    ///
    /// Returns why the settings could not be written.
    pub fn set_folder_names_in_tabs(&mut self, shows: bool) -> Result<(), String> {
        self.settings.shows_folder_names_in_tabs = shows;
        self.write_settings()
    }

    /// Keeps whether the lines of files fold at the width of their pane, for
    /// every file, and writes the settings. The pages that show take it up at
    /// the next frame.
    ///
    /// Returns why the settings could not be written.
    pub fn set_wraps_lines(&mut self, wraps: bool) -> Result<(), String> {
        self.settings.wraps_lines = wraps;
        self.write_settings()
    }

    /// Keeps `level` as how large `part` shows, everywhere and in the next
    /// runs. The settings are written a moment after the last one
    /// (`write_zoom_in_time`).
    ///
    /// Needed apart from `write_settings`: a turn of the wheel is many levels,
    /// one after the other.
    pub fn set_zoom(&mut self, part: ZoomPart, level: f32) {
        self.settings.zoom.set(part, level);
        self.zoom_written_in_sec = Some(ZOOM_KEPT_AFTER_SEC);
    }

    /// Zooms `part` as the person did over one of its boxes: `heard` is what
    /// the `on:zoom=` line there heard.
    pub fn take_zoom(&mut self, part: ZoomPart, heard: EventKind) {
        if self.settings.zoom.take(part, heard, self.settings.zoom_wheel_step) {
            self.zoom_written_in_sec = Some(ZOOM_KEPT_AFTER_SEC);
        }
    }

    /// Keeps `step` as how much larger a notch of the wheel makes a part, for
    /// the next runs too.
    ///
    /// Returns why the settings could not be written.
    pub fn set_zoom_wheel_step(&mut self, step: WheelStep) -> Result<(), String> {
        self.settings.zoom_wheel_step = step;
        self.write_settings()
    }

    /// Writes the zoom levels once none has changed for a moment. The window's
    /// page calls it each frame, `dt_sec` after the last.
    ///
    /// Gotcha: says nothing of a write the OS refuses. The person looks at what
    /// they zoom, and the next write tries again.
    pub(crate) fn write_zoom_in_time(&mut self, dt_sec: f32) {
        let Some(left) = self.zoom_written_in_sec else { return };
        let left: f32 = left - dt_sec;
        self.zoom_written_in_sec = (left > 0.0).then_some(left);
        if left <= 0.0 && let Err(why) = self.write_settings() {
            log::warn!("STORVALD_SETTINGS the zoom is not kept: {why}");
        }
    }

    /// Writes the settings now: a level was picked in Settings, which says when
    /// it cannot be kept.
    pub(crate) fn write_zoom(&mut self) -> Result<(), String> {
        self.zoom_written_in_sec = None;
        self.write_settings()
    }

    /// Whether a zoom level waits to be written: frames go on until it is.
    pub(crate) fn is_zoom_to_be_written(&self) -> bool {
        self.zoom_written_in_sec.is_some()
    }

    /// Keeps `look` as how the next preview opened tries its page, for the
    /// next runs too, and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_preview_look(&mut self, look: settings::PreviewLook) -> Result<(), String> {
        self.settings.preview = look;
        self.write_settings()
    }

    /// Keeps whether a `.gogo` file that opens shows its page beside its text,
    /// for the next runs too, and writes the settings. Files that are open stay
    /// as they are.
    ///
    /// Returns why the settings could not be written.
    pub fn set_gogo_preview(&mut self, preview: settings::GogoPreview) -> Result<(), String> {
        self.settings.gogo_preview = preview;
        self.write_settings()
    }

    /// Keeps `look` as how the next program that runs live shows, for the next
    /// runs too, and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_live_look(&mut self, look: settings::LiveLook) -> Result<(), String> {
        self.settings.live = look;
        self.write_settings()
    }

    /// Keeps `height` as the height of the readout under a `.gogo` file's
    /// page, for every file and the next runs, and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_why_panel_height(&mut self, height: u32) -> Result<(), String> {
        self.settings.why_panel_height = Some(height);
        self.write_settings()
    }

    /// Where updates come from: what was picked in Settings. Never picked, the
    /// released versions for a program GitHub built, and a local build for one
    /// a person built, whose changes a release would throw away.
    pub fn updates_from(&self) -> UpdatesFrom {
        self.settings.updates.unwrap_or(if update::own_build().is_some() { UpdatesFrom::Stable } else { UpdatesFrom::LocalBuild })
    }

    /// Looks for Storvald's own sources among the open projects, on a thread,
    /// when this program updates itself and none are known yet. The window's
    /// page follows them from its next frame on (`follow_found_sources`),
    /// whichever tab is picked.
    ///
    /// Needed off the window's thread: it reads a file a project, and a drive
    /// may sleep.
    pub fn look_for_own_sources(&self) {
        if self.own_program.is_none() || self.own_sources.is_some() || self.tabs.projects.is_empty() {
            return;
        }
        let folders: Vec<PathBuf> = self.tabs.projects.iter().map(|project| project.folder.clone()).collect();
        let (found, waker): (Arc<Mutex<Option<PathBuf>>>, Waker) = (self.found_own_sources.clone(), self.waker.clone());
        // An error: the OS has no thread to give, and Storvald builds nothing
        // until a project opens.
        let _ = std::thread::Builder::new().name("storvald-own-sources".to_string()).spawn(move || {
            let Some(sources) = folders.into_iter().find(|folder| own_build::is_storvalds_sources(folder)) else { return };
            *found.lock().unwrap_or_else(PoisonError::into_inner) = Some(sources);
            waker.wake();
        });
    }

    /// Takes what `look_for_own_sources` found: with "Local build" picked the
    /// sources are built after each change from now on.
    ///
    /// Returns their folder, to watch it; `None` when there is nothing new, or
    /// their project closed meanwhile.
    pub(crate) fn follow_found_sources(&mut self) -> Option<PathBuf> {
        let folder: PathBuf = self.found_own_sources.lock().unwrap_or_else(PoisonError::into_inner).take()?;
        if self.own_sources.is_some() || self.tabs.project(&folder).is_none() {
            return None;
        }
        self.own_sources = Some(folder.clone());
        self.is_update_look_stale = true;
        self.follow_local_build();
        Some(folder)
    }

    /// Looks for the programs Storvald needs on the PC, on a thread. The
    /// window's page takes the answer at its next frame (`follow_needed`).
    /// `is_again`: the person asked for it.
    ///
    /// Needed off the window's thread: a folder of the `PATH` may lie on a
    /// drive that sleeps, or on another PC.
    pub fn look_for_needed(&mut self, is_again: bool) {
        let Some(programs) = self.programs.clone() else { return };
        self.found_missing = Arc::default();
        let (found, waker): (Arc<Mutex<Option<Missing>>>, Waker) = (self.found_missing.clone(), self.waker.clone());
        // An error: the OS has no thread to give, and what is missing says so
        // where it is used.
        let _ = std::thread::Builder::new().name("storvald-needed".to_string()).spawn(move || {
            programs.follow_path_of_pc();
            let is_missing = |needed: Needed| !programs.has(needed);
            let missing: Missing = Missing { git: is_missing(Needed::Git), claude_code: is_missing(Needed::ClaudeCode), rust: is_missing(Needed::Rust), is_again };
            *found.lock().unwrap_or_else(PoisonError::into_inner) = Some(missing);
            waker.wake();
        });
    }

    /// Takes what `look_for_needed` found. "Local build" starts with Rust, and
    /// waits for it.
    ///
    /// Returns whether it is something else than before.
    pub(crate) fn follow_needed(&mut self) -> bool {
        let Some(missing) = self.found_missing.lock().unwrap_or_else(PoisonError::into_inner).take() else { return false };
        if std::mem::replace(&mut self.missing, missing) == missing {
            return false;
        }
        self.follow_local_build();
        true
    }

    /// Starts Storvald's own build when "Local build" is picked, its sources
    /// are open and Rust is there, and stops it when one of them is no more.
    fn follow_local_build(&mut self) {
        let sources: Option<PathBuf> = self.own_sources.clone().filter(|_| self.updates_from() == UpdatesFrom::LocalBuild && !self.missing.rust);
        if self.own_build.as_ref().map(|build| &build.folder) == sources.as_ref() {
            return;
        }
        if let Some(build) = self.own_build.take() {
            build.stop();
        }
        if let (Some(folder), Some(own)) = (sources, &self.own_program) {
            let build: Arc<OwnBuild> = OwnBuild::new(&folder, own.clone(), self.programs.clone(), self.settings.is_auto_build_on, self.waker.clone());
            // Sources built before are built at once: they may have changed
            // since.
            build.changed(std::slice::from_ref(&folder));
            self.own_build = Some(build);
        }
        self.is_update_look_stale = true;
    }

    /// Has Storvald build each change of its own sources by itself, or only
    /// at a press on Build, and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_auto_build(&mut self, is_on: bool) -> Result<(), String> {
        self.settings.is_auto_build_on = is_on;
        if let Some(build) = &self.own_build {
            build.set_auto(is_on);
        }
        self.write_settings()
    }

    /// Looks for a new version on GitHub from now on, on a thread, when
    /// updates come from there, and stops a look in the release picked before.
    /// `is_now`: whenever the last look was.
    pub fn look_for_updates(&mut self, is_now: bool) {
        let from: UpdatesFrom = self.updates_from();
        let release: Option<Release> = self.releases.as_ref().and_then(|releases| releases.picked(from));
        if let Some(check) = self.update_check.take_if(|check| Some(check.release()) != release.as_ref()) {
            check.stop();
            self.is_update_look_stale = true;
        }
        let (Some(own), Some(data)) = (&self.own_program, &self.data_folder) else { return };
        let rules: Arc<RulesAndSkills> = Arc::new(RulesAndSkills { sets: &system_set::SETS, data: data.clone() });
        if let (Some(release), None) = (release, &self.update_check) {
            let parts: Vec<Arc<dyn ReleasePart>> = vec![rules.clone()];
            self.update_check = Some(UpdateCheck::start(release, data, parts, own.clone(), is_now, self.waker.clone()));
        }
        // Rules and skills taken from GitHub before stay in use. One a person
        // built has its own: those of its sources.
        if from.release().is_none() && update::own_build().is_some() {
            let waker: Waker = self.waker.clone();
            // An error: the OS has no thread to give, and Storvald uses the
            // ones it carries.
            let _ = std::thread::Builder::new().name("storvald-rules".to_string()).spawn(move || {
                if rules.read_kept() {
                    waker.wake();
                }
            });
        }
    }

    /// Has updates come from `from`, from now on, and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_updates_from(&mut self, from: UpdatesFrom) -> Result<(), String> {
        self.settings.updates = Some(from);
        self.look_for_updates(true);
        self.follow_local_build();
        self.write_settings()
    }

    /// Writes the settings into their file, when there is one.
    fn write_settings(&self) -> Result<(), String> {
        match &self.data_folder {
            Some(folder) => self.settings.write(&folder.join(settings::FILE_NAME)),
            None => Ok(()),
        }
    }
}

/// What starts `claude` (`AppState::claude_starter`).
struct ClaudeStarter {
    programs: Option<Arc<dyn Programs>>,
    claude_folder: Option<PathBuf>,
    data_folder: Option<PathBuf>,
    /// Where a Rinko may be, which `claude` asks a program that runs live with
    /// (`RinkoPlaces`).
    own_rinko: Option<PathBuf>,
    own_sources: Option<PathBuf>,
}

impl ClaudeStarter {
    /// The start of `claude` on `conversation` of `session`, of the project in
    /// `project`.
    ///
    /// Storvald's own rules and skills are written first, where `claude`
    /// reads them (`system_set`), and the session's settings into its folder.
    ///
    /// Refuses a conversation that is open in another program: two that
    /// write one conversation lose messages of it. Asking takes a fifth of a
    /// second, once at each start.
    ///
    /// Returns why it cannot start, in words for the person.
    fn start(&self, project: &Path, session: &Session, conversation: Conversation<'_>, shown_in: ShownIn) -> Result<ProgramStart, String> {
        // Every start writes the same files, and the threads of two terminals
        // may each have one.
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let programs: &Arc<dyn Programs> = self.programs.as_ref().ok_or(NO_CLAUDE_NOTE)?;
        let claude: PathBuf = programs.claude().ok_or(NO_CLAUDE_NOTE)?;
        if let Conversation::GoOn(id) = conversation
            && let Some(elsewhere) = programs.sessions().unwrap_or_default().into_iter().find(|live| live.id == id && live.runs_in != RunsIn::Storvald)
        {
            return Err(format!("\u{201C}{}\u{201D} is open in {}. Go on with it there, or close it there first: two programs on one conversation lose messages.", session.title(), elsewhere.runs_in.name()));
        }
        if let Some(folder) = &self.claude_folder {
            write_rules(folder)?;
        }
        let plugin: Option<PathBuf> = self.data_folder.as_deref().map(|data| write_plugin(data, self.claude_folder.as_deref(), !LivePrograms::of(project).all.is_empty())).transpose()?;
        let folder: PathBuf = session.path(project);
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let storvald: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
        let rinko: Option<PathBuf> = programs.rinko(RinkoPlaces { this_program: self.own_rinko.as_deref(), own_sources: self.own_sources.as_deref() });
        // The one in `storvald` it finds itself.
        let settings: PathBuf = write_settings(&folder, &storvald, rinko.as_deref().filter(|rinko| *rinko != storvald))?;
        let start_of = match shown_in {
            ShownIn::Chat => session_in_chat,
            ShownIn::Terminal => session_in_terminal,
        };
        let mut start: ProgramStart = start_of(&claude, project, conversation, session.name.as_deref(), Some(&settings), plugin.as_deref());
        // First: `--allowedTools` takes every word after it.
        start.args.splice(0..0, Picked::read(&folder).args());
        Ok(start)
    }

    /// The start of `claude` in a terminal for the session in the folder
    /// `session` of the project in `project`, on its last conversation.
    ///
    /// Returns why it cannot start, in words for the person.
    fn start_in_terminal(&self, project: &Path, session: &str) -> Result<ProgramStart, String> {
        let session: Session = session_in(project, session)?;
        let conversation: Conversation<'_> = session.to_go_on(project, self.claude_folder.as_deref())?;
        self.start(project, &session, conversation, ShownIn::Terminal)
    }

    /// The start of `claude` in `chat`.
    ///
    /// Returns why it cannot start, in words for the person.
    fn start_in_chat(&self, chat: &Chat) -> Result<ChatStart, String> {
        let session: Session = session_in(&chat.project, &chat.session)?;
        let id: &str = session.conversation().ok_or_else(|| format!("{} names no conversation to go on with.", chat_path(&chat.session)))?;
        // Its file says whether something was said in it before.
        chat.load();
        let conversation: Conversation<'_> = if chat.has_begun() { Conversation::GoOn(id) } else { Conversation::New(id) };
        let start: ProgramStart = self.start(&chat.project, &session, conversation, ShownIn::Chat)?;
        Ok(ChatStart { start, is_nameless: session.name.is_none() })
    }
}

/// The session in the folder `session` of the project in `project`.
///
/// Returns that there is none any more, in words for the person.
fn session_in(project: &Path, session: &str) -> Result<Session, String> {
    sessions_of(project).into_iter().find(|kept| kept.folder == session).ok_or_else(|| format!("{} has no session any more.", chat_path(session)))
}

/// What Storvald's window does beside its pages: goes on with the programs a
/// keeper ran while Storvald restarted (`AppState::go_on_with_kept_programs`),
/// has Remote Control on again where the person left it on, looks for updates
/// and for the programs it needs, and deletes programs of earlier updates
/// (`updates::delete_old_programs`).
pub struct WindowHooks;

impl turbodot::hooks::Hooks<AppState> for WindowHooks {
    type GpuStart = WindowHooks;

    fn gpu_start(&mut self) -> WindowHooks {
        WindowHooks
    }

    /// Once the window shows: nothing of it slows the start down.
    fn first_frame_drawn(&mut self, cx: &mut turbodot::hooks::Cx<'_, AppState>) {
        let app: &mut AppState = cx.program.app_mut();
        app.go_on_with_kept_programs();
        app.bring_remote_control_back();
        app.look_for_updates(false);
        app.look_for_own_sources();
        app.look_for_needed(false);
        if app.own_program.is_some() {
            let data: Option<PathBuf> = app.data_folder.clone();
            // An error: the OS has no thread to give, and they go at a later
            // start.
            let _ = std::thread::Builder::new().name("storvald-old-programs".to_string()).spawn(move || {
                data.iter().for_each(|data| live_program::delete_downloaded(data));
                // Last: it waits for those that still run.
                updates::delete_old_programs();
            });
        }
    }
}

impl turbodot::hooks::GpuStartHooks for WindowHooks {
    type Parts = ();

    fn build_parts(&mut self, _gpu: &turbodot::hooks::GpuStartCx<'_>) {}
}

/// How a program of Storvald's pages starts (`program`).
#[derive(Clone, Default)]
pub struct Start {
    /// True: a debug build with its source folder follows the `.gogo`
    /// files, a save shows in the running window. A test leaves it
    /// false: no page changes under it.
    pub does_follow_page_files: bool,
    /// Folder of what is kept between runs: `settings.json` and
    /// `tabs.json` are read from it, once, and written to it as they
    /// change. `None`: a first start, kept nowhere.
    pub data_folder: Option<PathBuf>,
    /// Folder of the person's own rules, memory and skills
    /// (`settings::claude_folder`). `None`: a project's page lists the
    /// project's alone.
    ///
    /// Needed so a test lists no file of the PC it runs on.
    pub claude_folder: Option<PathBuf>,
    /// The programs beside the window (`programs::OsPrograms`). `None`:
    /// none, so a test starts no program.
    pub programs: Option<Arc<dyn Programs>>,
    /// How long the first frame of a page waits for what is read from the disk.
    /// `None`: a few milliseconds, and what takes longer shows later.
    ///
    /// Needed by a test of what is in that frame: on a machine busy with
    /// other tests a read takes longer than a person would wait.
    pub longest_wait: Option<Duration>,
    /// What builds Storvald and puts a new program in its place
    /// (`turbodot::updates::RunningProgram`). `None`: this program never builds itself,
    /// so a test runs no build.
    pub own_program: Option<Arc<dyn OwnProgram>>,
    /// The releases that are new versions (`Releases::of_storvald`). `None`:
    /// updates never come from there, so a test asks nothing of GitHub.
    pub releases: Option<Releases>,
    /// This program, when it has Rinko in it, which runs a project live
    /// (`live_program::find_rinko`).
    pub own_rinko: Option<PathBuf>,
}

impl Start {
    /// How the window starts on the person's PC, with its files in
    /// `data_folder`.
    ///
    /// `runs_live`: Rinko runs it from its sources (`turbodot::live_data_dir`).
    /// It gets no updates then and builds no Storvald: the program that runs is
    /// Rinko's, and a new version would take that one's place. `own_rinko`: see
    /// the field.
    pub fn on_this_pc(data_folder: PathBuf, runs_live: bool, own_rinko: Option<PathBuf>) -> Start {
        let programs: Arc<KeptPrograms> = Arc::new(KeptPrograms::new(&data_folder, KeeperStart::ThisProgram));
        let own_program: Arc<dyn OwnProgram> = Arc::new(RunningProgram);
        Start {
            does_follow_page_files: true,
            data_folder: Some(data_folder),
            claude_folder: settings::claude_folder(),
            programs: Some(programs),
            longest_wait: None,
            own_program: (!runs_live).then_some(own_program),
            releases: (!runs_live).then(Releases::of_storvald),
            own_rinko,
        }
    }
}

/// Makes Storvald's pages, open on the window's page with the tabs of the
/// last run, with no window. A first start has Home alone.
///
/// Gotcha: reads its few small files here, before the first page is made. Of
/// the projects only the picked one is read from the disk, on a thread
/// that works while the window is made.
///
/// Returns why pages cannot show.
pub fn program(start: Start) -> Result<Program<AppState>, String> {
    program_on(ShellPage::default(), start)
}

/// As `program`, open on `first` in place of the window's page.
///
/// Needed by a test of one page: it starts on that page, with no page
/// under it and no slide to wait out.
pub fn program_on<P: IntoPage<AppState, Kind>, Kind>(first: P, start: Start) -> Result<Program<AppState>, String> {
    let settings: Settings = start.data_folder.as_deref().map(|folder| Settings::read(&folder.join(settings::FILE_NAME))).unwrap_or_default();
    let tabs: OpenTabs = start.data_folder.as_deref().map(|folder| OpenTabs::read(&folder.join(open_tabs::FILE_NAME))).unwrap_or_default();
    let crash_note: Option<String> = start.data_folder.as_deref().and_then(turbodot::take_crash_note);
    let does_follow_page_files: bool = start.does_follow_page_files;
    // State takes program's waker as it is made: first page opens inside the
    // constructor, and with it last run's project, its chats and its live run,
    // which each hand state's waker to a thread.
    let make_app = move |waker: Waker| {
        let mut app: AppState = AppState { settings, zoom_written_in_sec: None, written_tabs: tabs.clone(), tabs, kept_typing: KeptTyping::read(start.data_folder.as_deref()), models: Arc::new(KnownModels::new(start.data_folder.as_deref())), data_folder: start.data_folder, claude_folder: start.claude_folder, programs: start.programs, longest_wait: start.longest_wait, waker, terminals: Vec::new(), next_terminal: 0, ran_code: None, chats: Vec::new(), live_runs: Vec::new(), ending_apps: Vec::new(), quiet_build: None, built_ahead: Vec::new(), own_rinko: start.own_rinko, unsaved_files: Vec::new(), typed_gogo: TypedGogo::default(), file_typing_count: 0, own_program: start.own_program, own_sources: None, found_own_sources: Arc::default(), own_build: None, releases: start.releases, update_check: None, is_update_look_stale: false, missing: Missing::default(), found_missing: Arc::default(), kept_chats: FoundChats::default(), remote_chats: None, first_message: None, crash_note, tree_notes: Vec::new(), closed_guests: Vec::new() };
        app.bring_terminals_back();
        app
    };
    let mut program: Program<AppState> = Program::new_with_waker(&ui::BUILT, make_app, first)?;
    if does_follow_page_files {
        program.follow_page_files();
    }
    program.add_symbol_font();
    Ok(program)
}

/// Makes the pages with no window and lays them out, as the window's first
/// frame does, with no data: nothing is read or written.
///
/// Needed before a new program takes the place of the one that runs
/// (`update`): one that cannot start never does.
///
/// Returns what `storvald self-check` prints; or why the pages cannot show.
pub fn self_check() -> Result<String, String> {
    let mut program: Program<AppState> = program(Start::default())?;
    for _ in 0..2 {
        program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0);
    }
    Ok(updates::starts_line(concat!("storvald ", env!("CARGO_PKG_VERSION"))))
}
