//! A project's page: what the window shows under its strip of tabs
//! while the project's tab is picked. Picture: `ui/project_page.gogo`.
//!
//! At its left, the side pane: one tree with a row for each of its lists
//! (`side_rows`). "Working on" has the sessions of Claude Code at work in
//! the project (`session_watch`), the terminals Storvald opened (`terminal`),
//! and the sessions that have ended: what Storvald started (`sessions`), and
//! what was held elsewhere (`conversations`); Todos every todo file of the
//! project; "Skills & rules" what an AI agent reads there (`ai_files`); and
//! Files the project's folders and files. A folder is read from the disk when
//! it opens, so a project of many thousand files costs the folders that are
//! open and no more.
//!
//! The tree follows the disk: a file that is made, renamed or deleted
//! comes and goes in it, and a `.md` file with items that have a status
//! (`tracker`) shows how much of them is completed, counted again as the
//! file is saved. A folder's row shows it for all the todo files in it,
//! at any depth, once the project was looked through: a moment after the
//! page's first frame, on a thread (`project_files`).
//!
//! A file that is pressed shows in a pane beside the tree (`file_page`). The
//! next one takes its place, so a look through ten files leaves one tab; a
//! double click keeps it. A chat (`chat_page`), a terminal (`terminal_page`) and
//! "Create" (`create_page`) are panes there too. The panes are a Dock's: the
//! person sizes them.
//!
//! The page opens as it was left (`open_tabs`): its open folders, its open
//! files, where each pane is, and where the tree was scrolled to. A file with
//! typing that an earlier run could not save is open too (`kept_typing`).

mod create;
mod dragged_rows;
mod file_menu;
mod find_all;
pub mod jumps;
mod new_tab_buttons;
mod tree_button;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use turbodot::ChildPageBoxId;
use turbodot::gogo::dock::OutsidePane;
use turbodot::gogo::{CodeBlock, ImageKey, Key, Mods, Side};
use turbodot::prelude::*;

use crate::ai_files::{AiFiles, AiFolders, path_text};
use crate::chat::Chat;
use crate::chat_page::ChatPage;
use crate::claude_code::{LiveSession, ProgramStart, RunsIn, new_session_id};
use crate::conversations::Kept;
use crate::create_page::CreatePage;
use crate::file_icons::icon_of;
use crate::file_names::Made;
use crate::file_page::{FilePage, PlaceLeft, PlaceToShow};
use crate::home_page::project_name;
use crate::kept_terminals::OpenTerminal;
use crate::find_key::FindKey;
use crate::live_line::LiveLine;
use crate::live_page::LivePage;
use crate::live_pick::Line;
use crate::live_program::{LiveProgram, LivePrograms};
use crate::needed::{self, Needed};
use crate::go_to_page::{Found, GO_TO_KEY, GO_TO_ROWS, GoToPage, Letters, Rank, is_go_to_key};
use crate::open_tabs::{CreateLeft, OpenProject, OpenTabs, TopRow, folder_beside};
use crate::pane_kind::{CREATE_PATH, LIVE_PATH, PaneKind, TREE_PATH, guest_path, is_tree, project_and_path};
use crate::project_files::{FileRow, LEFT_OUT, Read, Reading, TodoFiles, count, folder_of, is_in, is_todo_file, key_of, project_rows};
use crate::preview_page::is_gogo;
use crate::programs::shell_in;
use crate::run_command;
use crate::project_setup::{keep_memory_inside, says_where_memory_is};
use crate::project_tree_page::{ProjectTreePage, TreeNoted, TreeStart};
use crate::session_watch::{Look, SessionWatch};
use crate::sessions::{Session, chat_path, make_session, session_of_chat, session_of_file, sessions_of, stamp_now};
use crate::settings::UpdatesFrom;
use crate::settings_page::SettingsPage;
use crate::shell_page::ShellPage;
use crate::side_rows::{BUSY, List, RUN_LIVE, RowKey, SessionDoes, Sessions, SideRow, ai_rows, private_memory_group, project_file_rows, todo_rows, work_rows};
use crate::system_set::{SETS, carried_words, is_carried};
use crate::terminal::{Begin, Run, Terminal, terminal_of_path, terminal_path};
use crate::terminal_page::TerminalPage;
use crate::tracker::Progress;
use crate::ui::assets::icons;
use crate::ui::project_page::{Handler, NAMES, PAGE, Pane, Theme};
use crate::ui::project_tree_page::{Handler as TreeHandler, NAMES as TREE};
use crate::zoom_parts;
use crate::{AppState, UnsavedFile};
use file_menu::{DeleteQuestion, Deleting, Naming, shown};
use find_all::FindAll;
use jumps::Jumps;
use new_tab_buttons::NewTab;
use tree_button::TreeButton;

/// How long one frame may count todo files that were saved: the rest
/// waits for the next frame, so a checkout that writes hundreds of them
/// stops no scroll.
const COUNT_A_FRAME: Duration = Duration::from_millis(4);

/// How long the page's first frame waits for its files: they come in a
/// few milliseconds, and the page opens with its tree in it. A drive that
/// is asleep or gone takes longer, and the page opens without.
const WAIT_FOR_ROWS: Duration = Duration::from_millis(100);

/// What Files says while its first rows have not come.
const READING_NOTE: &str = "Reading the folder…";

/// What Files says when the project's folder has nothing in it, and when it
/// is not there.
const EMPTY_NOTE: &str = "This folder is empty.";
const GONE_NOTE: &str = "Missing folder";

/// What Todos says until the project was looked through, and after that
/// when it has none.
const LOOKING_NOTE: &str = "Looking through the project…";
const NO_TODO_NOTE: &str = "No todo*.md file yet.";

/// How large the Ctrl+P box is, as `ui/project_page.gogo` writes it, and how
/// far under its window's top. A pane's window that is smaller leaves it less,
/// with this much free at its sides.
const GO_TO_WIDTH_EPX: Epx = Epx(560.0);
const GO_TO_HEIGHT_EPX: Epx = Epx(392.0);
const GO_TO_TOP_EPX: Epx = Epx(48.0);
const GO_TO_EDGE_EPX: Epx = Epx(8.0);

/// The key the box of the pane "Project" keeps the tree's page under.
const TREE_KEY: &str = "tree";

/// How many of the conversations Claude Code keeps are kept for the first
/// frame of the next start, the last used (`OpenProject::last_look`).
///
/// Needed so a project with years of them reads no longer at a start. The
/// look a moment later lists them all.
const CONVERSATIONS_FOR_THE_FIRST_FRAME: usize = 50;

/// What a project's first read reads (`Reading::shown`).
struct FirstRead {
    /// The folders that were open.
    open: HashSet<String>,
    /// The first row in view.
    top: Option<String>,
    /// The open files, each asked about: is it still there?
    asked_about: Vec<String>,
}

/// A row of the side pane as the tree takes it. `progress` is what its file
/// tracks, or the todo files in its folder or its list together; `None` for
/// a file that tracks nothing, a folder that holds none, and one not counted
/// yet. `private` is how many files of the project stay on this PC.
fn item_of(row: &SideRow, progress: Option<&Progress>, private: usize) -> Item {
    let mut fields: Vec<(String, ItemValue)> = vec![
        ("key".to_string(), ItemValue::Str(row.key.text())),
        ("title".to_string(), ItemValue::Str(row.title.clone())),
        ("level".to_string(), ItemValue::Int(i64::from(row.level))),
        ("is_leaf".to_string(), ItemValue::Bool(row.is_leaf)),
    ];
    fields.extend(file_menu::menu_fields(&row.key));
    let row_type: &str = match &row.key {
        RowKey::List(list) => {
            let warning: String = if *list == List::SkillsAndRules && private > 0 { format!("{private} private") } else { String::new() };
            fields.push(("warning".to_string(), ItemValue::Str(warning)));
            fields.push(("percent_text".to_string(), ItemValue::Str(percent_text(progress))));
            "list"
        }
        RowKey::Group(_) => {
            fields.push(("count".to_string(), ItemValue::Str(row.count.map(|count| count.to_string()).unwrap_or_default())));
            "group"
        }
        // The last one has no row but with a field in it (`Naming::item`).
        RowKey::NewSession | RowKey::Create | RowKey::NewTerminal | RowKey::NewName => "action",
        RowKey::Session(_) | RowKey::EarlierSession(_) | RowKey::Conversation(_) | RowKey::Terminal(_) | RowKey::LiveRun => {
            fields.extend(icon_of_row(row, progress).map(|icon| ("icon".to_string(), ItemValue::Picture(icon))));
            fields.extend(icon_or_sign(row.does));
            let said: String = row.said();
            // What waits for the person stands out, and says so in words too.
            let (status, warning): (&str, &str) = if row.is_warning || row.does == Some(SessionDoes::Asks) { ("", &said) } else { (&row.status, "") };
            fields.push(("status".to_string(), ItemValue::Str(status.to_string())));
            fields.push(("warning".to_string(), ItemValue::Str(warning.to_string())));
            fields.push(("said".to_string(), ItemValue::Str(said)));
            "session"
        }
        RowKey::PrivateNote => "note",
        RowKey::Words(_) => "words",
        RowKey::File(_) | RowKey::Todo(_) | RowKey::AiFile(_) | RowKey::Elsewhere(_) => {
            fields.extend(icon_of_row(row, progress).map(|icon| ("icon".to_string(), ItemValue::Picture(icon))));
            // A file that is there twice says that in the percent's place: one
            // is a rule or a skill, which tracks nothing.
            fields.push(("percent_text".to_string(), ItemValue::Str(if row.status.is_empty() { percent_text(progress) } else { row.status.clone() })));
            match progress.filter(|_| row.is_leaf) {
                Some(progress) => {
                    fields.push(("left".to_string(), ItemValue::Str(progress.in_short())));
                    fields.push(("percent".to_string(), ItemValue::Int(i64::from(progress.percent()))));
                    "tracker"
                }
                None => "file",
            }
        }
    };
    fields.push(("type".to_string(), ItemValue::Str(row_type.to_string())));
    Item::Record(fields)
}

/// Which of the three pictures of `ui/tab_icon.gogo` shows, as the fields of an
/// item: on the tab of a chat and on the row of a session.
fn icon_or_sign(does: Option<SessionDoes>) -> [(String, ItemValue); 3] {
    let (is_busy, asks): (bool, bool) = (does == Some(SessionDoes::Busy), does == Some(SessionDoes::Asks));
    [("icon_shows".to_string(), shown(!is_busy && !asks)), ("busy_shows".to_string(), shown(is_busy)), ("asks_shows".to_string(), shown(asks))]
}

/// The icon of a row of the side pane; for a row that makes something
/// ("+ New terminal"), which shows none there, the one its tab gets.
/// `progress`: as `item_of` takes it.
///
/// Returns `None` for a list, a group and a sentence.
fn icon_of_row(row: &SideRow, progress: Option<&Progress>) -> Option<ImageKey> {
    match &row.key {
        RowKey::Terminal(_) | RowKey::NewTerminal => Some(icons::TERMINAL),
        RowKey::LiveRun => Some(icons::LIVE),
        RowKey::Create => Some(icons::CREATE),
        RowKey::NewSession | RowKey::Session(_) | RowKey::EarlierSession(_) | RowKey::Conversation(_) => Some(icons::CLAUDE),
        RowKey::File(path) | RowKey::Todo(path) | RowKey::AiFile(path) | RowKey::Elsewhere(path) => Some(icon_of(path.rsplit('/').next().unwrap_or(path), row.is_leaf, progress.filter(|_| row.is_leaf))),
        RowKey::List(_) | RowKey::Group(_) | RowKey::NewName | RowKey::PrivateNote | RowKey::Words(_) => None,
    }
}

/// Changes the tree's rows with `change`, which gets the host of the tree's
/// page, and has the tree show the same files after it: rows above the ones
/// in view may come, go or grow.
///
/// A tree at its top stays there: what comes first shows.
fn keeping_its_place(host: &mut Host<AppState>, change: impl FnOnce(&mut Host<AppState>)) {
    ProjectPage::in_tree(host, |_, host| {
        let at: Option<RowAtTop> = host.ui.row_at_top(TREE.lists).filter(|_| host.ui.scroll_of(TREE.lists).y > Epx::ZERO);
        change(host);
        if let Some(at) = at {
            host.ui.set_row_at_top(TREE.lists, &at);
        }
    });
}

/// A pane that leaves the page of one project for the page of another one
/// (`ProjectPage::give_panes`, `ProjectPage::hand_out`). It stays of the
/// project it is of: its path there says so.
pub(crate) struct GivenPane {
    /// Its path as the page that takes it has it: `guest_path`, or for a
    /// pane of that page's own project, which comes home, its path there.
    path: String,
    /// The box its page is in, and the key that box keeps it under.
    /// `None`: its pane never showed, so no page was made.
    page: Option<(ChildPageBoxId, String)>,
    /// What its tab says. `None` for a pane that comes home: the page that
    /// takes it knows.
    look: Option<PaneLook>,
    /// Whether a `.gogo` file shows its page beside its text. `None`: the
    /// file opens now, as the settings say.
    shows_preview: Option<bool>,
    /// The file's page shows its lines: "Wrap" is over them.
    shows_lines: bool,
    /// The next file that opens takes its place (`temporary_files`).
    is_temporary: bool,
}

/// What the tab of a pane says. The project the pane is of knows it, also
/// where the pane lies in another project's page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaneLook {
    /// The file's name, or what a chat, a terminal or a program is called.
    title: String,
    icon: ImageKey,
    /// What the session of a chat does, which the icon shows. `None` for any
    /// other pane, and for a chat that does not run.
    does: Option<SessionDoes>,
    /// The name of the project the pane is of: small beside its title where
    /// panes of several projects lie in one page.
    project: String,
    /// What a tracker's items say, over its text. Empty for any other pane.
    progress: String,
}

/// The key of a row as `OpenProject` keeps it: a text that is no key is the
/// path of a file.
fn left_key(text: &str) -> RowKey {
    RowKey::of_text(text).unwrap_or_else(|| RowKey::File(text.to_string()))
}

/// `57%`; nothing for nothing.
fn percent_text(progress: Option<&Progress>) -> String {
    progress.map(|progress| format!("{}%", progress.percent())).unwrap_or_default()
}

/// The key of the row that is alone in the one with the key `key` and holds
/// others itself. `None`: there are more rows in it or none, or the one is a
/// leaf.
fn row_alone_in<'a>(rows: &'a [SideRow], key: &RowKey) -> Option<&'a RowKey> {
    let at: usize = rows.iter().position(|row| row.key == *key)?;
    let level: u16 = rows[at].level;
    let mut inside = rows[at + 1..].iter().take_while(|row| row.level > level).filter(|row| row.level == level + 1);
    inside.next().filter(|row| !row.is_leaf && inside.next().is_none()).map(|row| &row.key)
}

/// A project's page: the project's folder, the rows of its side pane as
/// they were last read, and how much of its todo files is done.
pub struct ProjectPage {
    folder: PathBuf,
    tabs_zoom: PageZoom,
    /// How the page was left, until its first rows show.
    left: Option<OpenProject>,
    /// What Files shows, in its order. Read again from the disk each time
    /// a folder opens.
    rows: Vec<FileRow>,
    /// What Files says while it has no row.
    files_note: &'static str,
    /// What an AI agent reads in the project, and where that lies.
    ai_files: AiFiles,
    ai_folders: AiFolders,
    /// The version of Storvald's rules and skills `ai_files` shows
    /// (`Sets::version`).
    set_version: u64,
    /// The sessions Storvald started in the project, the last one first.
    sessions: Vec<Session>,
    /// The sessions of Claude Code that run in it, whoever started them.
    live: Vec<LiveSession>,
    /// The conversations Claude Code keeps of it, but those of `live`.
    kept: Vec<Kept>,
    /// Follows them, while the page shows and "Working on" is open.
    watch: Option<SessionWatch>,
    /// The project's terminals that run or wait for a pane, as the rows show
    /// them.
    terminals: Vec<Arc<Terminal>>,
    /// How many of them are asleep (`Terminal::is_asleep`).
    asleep_terminals: usize,
    /// The project's chats that run, by their sessions' folders, as the rows
    /// show them: what each does.
    chats: Vec<(String, &'static str)>,
    /// The page shows: no other tab is picked.
    is_in_view: bool,
    tree_button: TreeButton,
    /// The rows that were open in the tree when the page was left.
    ///
    /// Needed until the tree's page is made, which may be in another
    /// project's page (`tree_start`).
    open_rows_left: Vec<ItemKey>,
    /// The page got its own `frame` since `work_on_unseen` last asked.
    had_frame: bool,
    /// What the person did in the tree is being carried out (`handle_tree`).
    is_opening_from_tree: bool,
    /// The person let go of a row of the tree over a project's panes.
    row_let_go: dragged_rows::RowLetGo,
    /// A new tab opens in the group of tabs in use, the tree's too
    /// (`open_new_tab`).
    is_opening_in_group_in_use: bool,
    /// The person is in another project or in Home, as the page shows it now
    /// (`follow_project_in_use`).
    is_in_other_project: bool,
    /// The files' tabs say their folders (`show_folder_names`).
    shows_folder_names: bool,
    /// The first answer of `claude` had the project set up.
    is_set_up: bool,
    /// The command that runs the project (`run_command`), and the terminal it
    /// was started in last.
    run_command: Option<String>,
    run_terminal: Option<u32>,
    /// Its programs that can run live, for "Run live".
    live_programs: Rc<LivePrograms>,
    /// What "Run live" says in the tree. `None`: it has no row.
    live_line: Option<LiveLine>,
    /// The open files that Files has under "Other open files".
    files_elsewhere: Vec<String>,
    /// The rows the side pane has, in its order: every list's, whether it
    /// is open or not.
    side_rows: Vec<SideRow>,
    /// How often the rows were read here, not by `reading`: rows it brings
    /// are older than one of these that came after its start.
    reads_of_rows: u32,
    /// What each `.md` file tracks, by its path: `None` for one that
    /// tracks nothing. A file not in it was not counted yet, or was
    /// saved since.
    counted: HashMap<String, Option<Progress>>,
    /// The paths still to count, first to last.
    to_count: VecDeque<String>,
    /// Every folder and `.md` file of the project but what git ignores.
    /// `None` until the project was looked through, a moment after the
    /// page's first frame.
    todo_files: Option<TodoFiles>,
    /// What Todos shows until then: the todo files of the last run.
    todos_before: Vec<String>,
    /// The todo files with nothing left to do, by their paths, as each was
    /// when it was counted last; of the last run until it is counted.
    done_todos: HashSet<String>,
    /// A file came into `done_todos` or left it since the rows were handed to
    /// the tree: one has its row in the wrong place.
    are_todo_rows_stale: bool,
    /// "Earlier" held no session when the rows were last handed to the tree.
    is_earlier_empty: bool,
    /// How much is done in each folder, by its path. Empty until then.
    folders: HashMap<String, Progress>,
    /// Folders that came and that the look through the project passed: git
    /// ignores them.
    passed: HashSet<String>,
    /// The read that runs, with `reads_of_rows` at its start.
    reading: Option<(Reading, u32)>,
    /// What the first read reads, until it starts (`start_first_read`).
    first_read: Option<FirstRead>,
    /// The whole project is to be looked through (again).
    is_look_due: bool,
    /// The page's first frame has waited for its rows (`WAIT_FOR_ROWS`).
    has_waited: bool,
    /// The `.md` files that changed while a read ran: it may have read
    /// them before.
    saved_since: HashSet<String>,
    /// The files that are open, by their paths, in the order they were
    /// opened.
    open_files: Vec<String>,
    /// Those of them that were looked at, not kept, in the order they were
    /// opened. The next file takes the place of the one in its group of tabs
    /// (`take_temporary`). A chat opened by a press on its row is one too,
    /// until something is typed in it (`keep_file`).
    temporary_files: Vec<String>,
    /// The sessions made for a look at a conversation held elsewhere, by their
    /// folders, in whose chats nothing was typed yet (`open_conversation`).
    /// Such a session goes with its tab: a look leaves nothing in the project.
    made_for_a_look: Vec<String>,
    /// Those whose pane showed, so it has the file's page (`FilePage`).
    files_with_page: HashSet<String>,
    /// The open files whose tabs show a dot: what was typed in them is not on
    /// the disk (`AppState::unsaved_files`).
    unsaved_shown: Vec<String>,
    /// The open files that show as lines, which "Wrap" folds: it stands over
    /// these (`note_lines`).
    files_of_lines: Vec<String>,
    /// "Wrap" is lit, as `Settings::wraps_lines` said last.
    is_wrap_lit: bool,
    /// The open `.gogo` files that show their text alone: "Preview" over them
    /// is not lit.
    files_without_preview: Vec<String>,
    /// A box picked in the program that runs live opens a file now
    /// (`go_beside_live_pick`).
    is_opening_for_live_pick: bool,
    /// A file to open ready to type in, until its page is made
    /// (`open_own_file`).
    typing_due: Option<String>,
    /// The open file whose pane was put in use last, by a press, a key or
    /// code: the tree selects a file when another one's pane is put in use.
    ///
    /// Needed so a press in the tree, then one in the pane of the same
    /// file, leaves the tree where the person put it.
    file_in_use: Option<String>,
    /// Where Alt+Left and Alt+Right go.
    jumps: Jumps,
    /// The box over the tree that finds words in all files.
    find: FindAll,
    /// What the tab "Create" says, or said when it closed (`create`).
    create: CreateLeft,
    /// A file whose page is to be made with this line of its text selected
    /// (`open_at`), until its pane shows.
    line_due: Option<(String, PlaceToShow)>,
    /// A file whose pane was picked before its page was made: the page
    /// takes the keyboard (`FilePage::take_keyboard`).
    keyboard_due: Option<String>,
    /// The panes of other projects that show here as guests, by their paths
    /// among the open files (`guest_path`): what the tab of each says.
    guests: HashMap<String, PaneLook>,
    /// The panes of this project that show as guests in another project's
    /// page, by their paths here, with that project's folder. None of them
    /// is among the open files: its pane is there.
    shown_elsewhere: Vec<(String, PathBuf)>,
    /// The files of this project that were opened, the last one first: what
    /// the Ctrl+P box lists before a letter is typed. No terminal is among
    /// them: it is no file.
    opened_last: Vec<String>,
    /// The Ctrl+P box shows over this page.
    shows_go_to: bool,
    /// The Ctrl+P box waits for the look through this project.
    is_asked_for_files: bool,
    /// The name that is typed in a row of Files.
    naming: Option<Naming>,
    /// The question before a delete, while it shows.
    delete_question: Option<DeleteQuestion>,
    /// The deletes that run.
    deleting: Vec<Deleting>,
    /// How "Show in Explorer" ended, while its thread runs.
    showing_in_folder: Option<Receiver<Result<(), String>>>,
    /// Where the person was in the open files that were renamed, by their new
    /// paths, until their pages are made.
    places_due: Vec<(String, PlaceLeft)>,
    /// The open files whose pages came with them from another project's
    /// page, until their boxes show them.
    files_moved: HashSet<String>,
}

impl ProjectPage {
    /// The page of a project, as it was left.
    pub fn new(left: OpenProject) -> ProjectPage {
        ProjectPage {
            folder: left.folder.clone(),
            tabs_zoom: PageZoom::new(zoom_parts::TABS),
            ai_folders: AiFolders { project: left.folder.clone(), system: None },
            todos_before: left.todo_files.clone(),
            done_todos: left.done_todo_files.iter().cloned().collect(),
            are_todo_rows_stale: false,
            is_earlier_empty: false,
            tree_button: TreeButton::new(left.is_tree_hidden),
            create: left.create.clone(),
            left: Some(left),
            rows: Vec::new(),
            files_note: READING_NOTE,
            ai_files: AiFiles::default(),
            set_version: SETS.version(),
            sessions: Vec::new(),
            live: Vec::new(),
            kept: Vec::new(),
            watch: None,
            terminals: Vec::new(),
            asleep_terminals: 0,
            chats: Vec::new(),
            is_in_view: false,
            open_rows_left: Vec::new(),
            had_frame: false,
            is_opening_from_tree: false,
            row_let_go: dragged_rows::RowLetGo::None,
            is_opening_in_group_in_use: false,
            is_in_other_project: false,
            shows_folder_names: false,
            is_set_up: false,
            run_command: None,
            run_terminal: None,
            live_programs: Rc::default(),
            live_line: None,
            files_elsewhere: Vec::new(),
            side_rows: Vec::new(),
            reads_of_rows: 0,
            counted: HashMap::new(),
            to_count: VecDeque::new(),
            todo_files: None,
            folders: HashMap::new(),
            passed: HashSet::new(),
            reading: None,
            first_read: None,
            is_look_due: true,
            has_waited: false,
            saved_since: HashSet::new(),
            open_files: Vec::new(),
            temporary_files: Vec::new(),
            made_for_a_look: Vec::new(),
            files_with_page: HashSet::new(),
            unsaved_shown: Vec::new(),
            files_of_lines: Vec::new(),
            is_wrap_lit: false,
            files_without_preview: Vec::new(),
            is_opening_for_live_pick: false,
            typing_due: None,
            file_in_use: None,
            jumps: Jumps::default(),
            find: FindAll::default(),
            line_due: None,
            keyboard_due: None,
            guests: HashMap::new(),
            shown_elsewhere: Vec::new(),
            opened_last: Vec::new(),
            shows_go_to: false,
            is_asked_for_files: false,
            naming: None,
            delete_question: None,
            deleting: Vec::new(),
            showing_in_folder: None,
            places_due: Vec::new(),
            files_moved: HashSet::new(),
        }
    }

    /// Every file of the project but what git ignores, by its path. `None`
    /// until the project was looked through.
    pub(crate) fn every_file(&self) -> Option<&HashSet<String>> {
        self.todo_files.as_ref().map(|found| &found.every_file)
    }

    /// Whether the file at `path` is one of the project's that git does not
    /// ignore, as far as the project was looked through.
    fn is_listed(&self, path: &str) -> bool {
        self.every_file().is_some_and(|files| files.contains(path))
    }

    /// Shows the Ctrl+P box over the window the person is in: this page's own,
    /// or that of the pane in use. A press on a row, or Enter, comes back as
    /// `go_to_found`.
    ///
    /// Needed by a terminal and by the program that runs live too: each hears
    /// every key, and hands this one on.
    pub fn open_go_to(&mut self, host: &mut Host<AppState>) {
        let in_use: Option<String> = ProjectPage::pane_in_use(host);
        let of: PathBuf = in_use.as_deref().map_or(self.folder.as_path(), |path| project_and_path(path, &self.folder).0).to_path_buf();
        let pane: NodeId = in_use.and_then(|path| ProjectPage::box_of(host, &path)).map_or(NAMES.side_pane, |(pane, _)| pane);
        ProjectPage::lay_go_to_over(host, pane);
        host.nav.show_child_page(NAMES.go_to, GO_TO_KEY, move || GoToPage::new(vec![of]));
        host.ui.set_visible(NAMES.go_to, true);
        self.shows_go_to = true;
    }

    /// The path of the pane the person pressed in or picked last. `None`: this
    /// project's own tree, or no pane yet.
    fn pane_in_use(host: &Host<AppState>) -> Option<String> {
        if let Some(Pane::File(ItemKey::Str(path))) = host.ui.picked_tab(NAMES.panes) { Some(path) } else { None }
    }

    /// Lays the Ctrl+P box over the window that `pane` is in: at the top of
    /// this page, or of the pane's own window, as wide and high as fits there.
    fn lay_go_to_over(host: &mut Host<AppState>, pane: NodeId) {
        let window = host.ui.runtime.pane_window_of(&host.ui.page, pane);
        let place: Option<RectEpx> = host.ui.runtime.pane_windows(&host.ui.page).into_iter().find(|look| Some(look.id) == window).map(|look| look.place);
        let (mut width, mut height, mut left, mut top): (Epx, Epx, Epx, Epx) = (GO_TO_WIDTH_EPX, GO_TO_HEIGHT_EPX, Epx::ZERO, GO_TO_TOP_EPX);
        if let Some(place) = place {
            width = width.min(place.w - GO_TO_EDGE_EPX * 2.0);
            height = height.min(place.h - GO_TO_TOP_EPX - GO_TO_EDGE_EPX);
            // A margin counts from this page's corner, under the window's tabs.
            let corner: PointEpx = host.ui.layout().map(|layout| layout.rect(NAMES.project_page).origin()).unwrap_or_default();
            left = place.x + (place.w - width) / 2.0 - corner.x;
            top = place.y + GO_TO_TOP_EPX - corner.y;
        }
        host.ui.runtime.set_prop(NAMES.go_to, prop::HALIGN, if place.is_some() { prop::Halign::Left } else { prop::Halign::Center });
        host.ui.runtime.set_prop(NAMES.go_to, prop::MARGIN_LEFT, left);
        host.ui.runtime.set_prop(NAMES.go_to, prop::MARGIN_TOP, top);
        host.ui.runtime.set_prop(NAMES.go_to, prop::WIDTH, width);
        host.ui.runtime.set_prop(NAMES.go_to, prop::HEIGHT, height);
    }

    /// Hides the Ctrl+P box.
    pub(crate) fn close_go_to(&mut self, host: &mut Host<AppState>) {
        self.shows_go_to = false;
        host.ui.set_visible(NAMES.go_to, false);
        host.nav.close_child_page(NAMES.go_to, GO_TO_KEY);
    }

    /// Opens the file at `path` of the project in `of`, which the person took
    /// in the Ctrl+P box, and closes the box. A file that is open shows where
    /// it is. Any other opens where the person is, or beside the program that
    /// runs live, which stays in view.
    pub(crate) fn go_to_found(&mut self, host: &mut Host<AppState>, of: &Path, path: &str) {
        let in_use: Option<String> = ProjectPage::pane_in_use(host);
        self.close_go_to(host);
        let here: String = self.path_here(of, path);
        if of != self.folder
            && !self.open_files.contains(&here)
            && let Some((shown_in, pane)) = ProjectPage::where_open(host, of, path)
        {
            return ProjectPage::show_pane(host, &shown_in, &pane);
        }
        match in_use.filter(|pane| PaneKind::of(project_and_path(pane, &self.folder).1) == PaneKind::Live) {
            Some(live) => self.go_beside(host, &live, here, None),
            None => self.open_in_tree(host, here),
        }
    }

    /// The folder of the project in whose page the file at `path` of the
    /// project in `of` is open, and its path there. `None`: it is not open, or
    /// that project's page is the one whose function runs.
    pub(crate) fn where_open(host: &mut Host<AppState>, of: &Path, path: &str) -> Option<(PathBuf, String)> {
        let mut shown_in: Option<PathBuf> = None;
        ProjectPage::with_project_page(host, of, |page, _| shown_in = page.shown_in(path).or_else(|| page.open_files.iter().any(|open| open == path).then(|| of.to_path_buf())));
        shown_in.map(|shown_in| (shown_in.clone(), if shown_in == of { path.to_string() } else { guest_path(of, path) }))
    }

    /// Has the whole project looked through for the Ctrl+P box, also while
    /// nobody sees the project (`work_on_unseen`).
    ///
    /// Returns whether it is already.
    pub(crate) fn look_through_for_go_to(&mut self) -> bool {
        self.is_asked_for_files = self.todo_files.is_none();
        !self.is_asked_for_files
    }

    /// The files of this project that answer `letters`, the best first, no
    /// more than the Ctrl+P box lists; with no letters, the files opened, the
    /// last one first. Until the project was looked through, only the files
    /// opened are known. `is_other`: the person is in another project.
    pub(crate) fn files_to_go_to(&self, letters: &Letters, is_other: bool) -> Vec<Found> {
        let open = self.open_files.iter().chain(self.shown_elsewhere.iter().map(|(path, _)| path)).filter(|path| PaneKind::of(path).is_on_disk());
        let opened = self.opened_last.iter().chain(open);
        let mut found: Vec<(Option<Rank>, &String)> = Vec::new();
        if letters.is_empty() {
            for path in opened {
                if !found.iter().any(|(_, other)| *other == path) && found.len() < GO_TO_ROWS {
                    found.push((None, path));
                }
            }
        } else {
            let known: Vec<&String> = match &self.todo_files {
                Some(todo_files) => todo_files.every_file.iter().collect(),
                None => opened.collect(),
            };
            found = known.into_iter().filter_map(|path| Some((Some(letters.rank(path, is_other)?), path))).collect();
            found.sort();
            found.dedup_by(|a, b| a.1 == b.1);
            found.truncate(GO_TO_ROWS);
        }
        found.into_iter().map(|(rank, path)| Found { rank, path: path.clone(), icon: icon_of(path.rsplit('/').next().unwrap_or(path), true, self.progress(path)) }).collect()
    }

    /// The person opened the file at `path` of this project: the Ctrl+P box
    /// lists it first.
    fn note_opened(&mut self, path: &str) {
        if PaneKind::of(path).is_on_disk() {
            self.opened_last.retain(|opened| opened != path);
            self.opened_last.insert(0, path.to_string());
            self.opened_last.truncate(GO_TO_ROWS);
        }
    }

    /// The project's folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// What Files has: what lies in the project's folder, and in each
    /// folder that is open.
    pub fn rows(&self) -> &[FileRow] {
        &self.rows
    }

    /// Every row of the side pane, those of closed lists too.
    pub fn side_rows(&self) -> &[SideRow] {
        &self.side_rows
    }

    /// Whether the page still reads the disk: its folders' percents may
    /// not be there yet.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || self.is_look_due || !self.to_count.is_empty()
    }

    /// What the file at `path` tracks, or the todo files in the folder
    /// there together ("" for the project's own); `None` when that is
    /// nothing or not counted yet.
    pub fn progress(&self, path: &str) -> Option<&Progress> {
        self.counted.get(path).and_then(Option::as_ref).or_else(|| self.folders.get(path))
    }

    /// Calls `call` with the tree's page and its host: the tree is a page of
    /// its own in the pane "Project" (`project_tree_page`), and its rows, its
    /// words and what is open in it are read and written there.
    ///
    /// The tree may be a guest in another project's page: it is found there
    /// by the box it was made in.
    ///
    /// Returns `None` when `call` did not run: the tree's page is not made
    /// yet, a moment after this page's `loaded`.
    pub(crate) fn in_tree<R>(host: &mut Host<AppState>, call: impl FnOnce(&mut ProjectTreePage, &mut Host<AppState>) -> R) -> Option<R> {
        let mut call = Some(call);
        let mut answer: Option<R> = None;
        host.with_child_page(NAMES.tree, |tree: &mut ProjectTreePage, host| answer = call.take().map(|call| call(tree, host)));
        if call.is_some() {
            let home: turbodot::ChildPageBoxId = host.child_page_box_id(NAMES.tree);
            host.with_every_page(|tree: &mut ProjectTreePage, host| {
                if tree.is_of(home)
                    && let Some(call) = call.take()
                {
                    answer = Some(call(tree, host));
                }
            });
        }
        answer
    }

    /// Whether `home` is this page's box for its tree: what a tree's page
    /// notes says its project so (`TreeNote::home`).
    pub(crate) fn is_home_of_tree(&self, host: &Host<AppState>, home: turbodot::ChildPageBoxId) -> bool {
        host.child_page_box_id(NAMES.tree) == home
    }

    /// Calls `call` with the page of the project in `folder`, in whichever
    /// window its tab is.
    ///
    /// Needed between a pane's own project and the project it is a guest in:
    /// neither page is in a box of the other.
    ///
    /// Returns false when `call` did not run: the project has no page (its
    /// tab is closed, or was not picked in this run), or its page's function
    /// is running.
    pub(crate) fn with_project_page(host: &mut Host<AppState>, folder: &Path, call: impl FnOnce(&mut ProjectPage, &mut Host<AppState>)) -> bool {
        let mut call = Some(call);
        host.with_every_page(|page: &mut ProjectPage, host| {
            if page.folder == folder
                && let Some(call) = call.take()
            {
                call(page, host);
            }
        });
        call.is_none()
    }

    /// The folders that are open in Files, by their paths.
    fn open_folders(host: &mut Host<AppState>) -> HashSet<String> {
        ProjectPage::in_tree(host, |_, host| host.ui.opened_keys(TREE.lists).iter().filter_map(|key| if let Some(RowKey::File(path)) = RowKey::of(key) { Some(path) } else { None }).collect()).unwrap_or_default()
    }

    /// Whether the row with the key `key` is open in the side pane.
    fn is_open(host: &mut Host<AppState>, key: &RowKey) -> bool {
        ProjectPage::in_tree(host, |_, host| host.ui.is_opened(TREE.lists, &ItemKey::from(key))).unwrap_or(false)
    }

    /// Opens the row with the key `key` in the side pane. Returns whether
    /// it was closed.
    fn open_row(host: &mut Host<AppState>, key: &RowKey) -> bool {
        ProjectPage::in_tree(host, |_, host| host.ui.set_opened(TREE.lists, &ItemKey::from(key), true)).unwrap_or(false)
    }

    /// The row with the key `row` takes the keyboard after the tree's next
    /// layout: the field for its name, or the question beside it, is gone.
    /// `None`: no row does.
    fn focus_row(host: &mut Host<AppState>, row: Option<&RowKey>) {
        let row: Option<ItemKey> = row.map(ItemKey::from);
        ProjectPage::in_tree(host, |tree, _| tree.focus_row_after_layout(row));
    }

    /// Takes away which row is picked in the side pane.
    fn pick_no_row(host: &mut Host<AppState>) {
        // An error: more than one key, which this is not.
        ProjectPage::in_tree(host, |_, host| _ = host.ui.set_selected(TREE.lists, &[]));
    }

    /// The project's todo files, by their paths: those of the last run until
    /// the project was looked through.
    fn todo_paths(&self) -> Vec<&String> {
        match &self.todo_files {
            Some(todo_files) => todo_files.files.iter().collect(),
            None => self.todos_before.iter().collect(),
        }
    }

    /// Whether Git leaves every private file of the project out of a commit:
    /// the look through the project passes what Git ignores. True until it
    /// is done.
    fn is_private_ignored(&self) -> bool {
        !self.todo_files.as_ref().is_some_and(|todo_files| self.ai_files.private.iter().any(|path| todo_files.every_file.contains(path)))
    }

    /// Reads the project's folder and every open folder from the disk
    /// and hands the tree its rows.
    ///
    /// Needed at each open of a folder, not once: a folder's files are
    /// not read before it opens, and what was read before may have
    /// changed on the disk since. The tree keeps each row's side (open,
    /// selected, under the keyboard's cursor) by its path.
    fn read_rows(&mut self, host: &mut Host<AppState>) {
        let open: HashSet<String> = ProjectPage::open_folders(host);
        self.rows = project_rows(&self.folder, &|path: &str| open.contains(path));
        self.reads_of_rows += 1;
        for row in self.rows.iter().filter(|row| row.is_file && is_todo_file(&row.path)) {
            if !self.counted.contains_key(&row.path) && !self.to_count.contains(&row.path) {
                self.to_count.push_back(row.path.clone());
            }
        }
        // Most are counted here: their rows come with their bars and move
        // no more.
        self.count_for(COUNT_A_FRAME);
        self.show_rows(host);
    }

    /// What the file of `row` tracks, or all of them for the list "Todos", as
    /// far as counted.
    fn progress_of_row(&self, row: &SideRow) -> Option<&Progress> {
        match &row.key {
            RowKey::List(List::Todos) => self.progress(""),
            RowKey::File(path) | RowKey::Todo(path) => self.progress(path),
            _ => None,
        }
    }

    /// The row `row` as the tree takes it.
    fn item(&self, row: &SideRow) -> Item {
        if let Some(item) = self.naming.as_ref().and_then(|naming| naming.item(row)) {
            return item;
        }
        item_of(row, self.progress_of_row(row), self.ai_files.private.len())
    }

    /// Puts the rows of every list together and hands them to the tree, with
    /// what each tracks.
    fn show_rows(&mut self, host: &mut Host<AppState>) {
        let mut rows: Vec<SideRow> = Vec::new();
        if host.app.programs.is_some() {
            let running: Vec<&str> = self.terminals.iter().filter(|terminal| !terminal.is_asleep()).filter_map(|terminal| terminal.session.as_deref()).collect();
            let terminals: Vec<(u32, &str, &str)> = self.terminals.iter().filter(|terminal| !terminal.has_claude()).map(|terminal| (terminal.id, terminal.title.as_str(), terminal.opened.as_str())).collect();
            rows.append(&mut work_rows(Sessions { live: &self.live, saved: &self.sessions, kept: &self.kept, running: &running, chats: &self.chats, looks: &self.made_for_a_look }, &terminals, self.live_line.as_ref()));
        }
        self.are_todo_rows_stale = false;
        rows.append(&mut todo_rows(self.todo_paths().into_iter(), &self.done_todos, if self.todo_files.is_none() { LOOKING_NOTE } else { NO_TODO_NOTE }));
        rows.append(&mut ai_rows(&self.ai_files, self.is_private_ignored()));
        let elsewhere: Vec<String> = self.open_elsewhere(&rows);
        let are_first_elsewhere: bool = self.files_elsewhere.is_empty() && !elsewhere.is_empty();
        self.files_elsewhere = elsewhere;
        let mut files: Vec<SideRow> = project_file_rows(&self.rows, &self.files_elsewhere, self.files_note);
        if let Some(naming) = &self.naming {
            naming.put_row(&mut files);
        }
        rows.append(&mut files);
        self.side_rows = rows;
        self.open_empty_earlier(host);
        if are_first_elsewhere {
            ProjectPage::open_row(host, &RowKey::other_open_files());
        }
        let items: Vec<Item> = self.side_rows.iter().map(|row| self.item(row)).collect();
        keeping_its_place(host, |host| {
            host.ui.set_items(TREE.rows, &items).expect("each row has a key of its own");
        });
        self.show_totals(host);
    }

    /// Opens "Earlier" as it becomes empty, at the first show too, so its line
    /// says why it holds no session. From there on it is as the person leaves
    /// it, and the first session that ends shows in it.
    fn open_empty_earlier(&mut self, host: &mut Host<AppState>) {
        let is_empty: bool = self.side_rows.iter().any(|row| row.key == RowKey::Words(List::WorkingOn));
        if is_empty && !self.is_earlier_empty {
            ProjectPage::open_row(host, &RowKey::earlier());
        }
        self.is_earlier_empty = is_empty;
    }

    /// Reads and counts the files in `to_count` until `time` is over, one
    /// at the least.
    ///
    /// Returns the paths it counted.
    fn count_for(&mut self, time: Duration) -> Vec<String> {
        let started: Instant = Instant::now();
        let mut out: Vec<String> = Vec::new();
        while let Some(path) = self.to_count.pop_front() {
            let progress: Option<Progress> = count(&self.folder, &path);
            self.note_count(path.clone(), progress);
            out.push(path);
            if started.elapsed() >= time {
                break;
            }
        }
        self.sum_folders();
        out
    }

    /// Notes that the file at `path` tracks `progress`, and whether it has
    /// nothing left to do.
    fn note_count(&mut self, path: String, progress: Option<Progress>) {
        let is_done: bool = progress.is_some_and(|progress| progress.is_done());
        self.are_todo_rows_stale |= if is_done { self.done_todos.insert(path.clone()) } else { self.done_todos.remove(&path) };
        self.counted.insert(path, progress);
    }

    /// Sums what the todo files in each folder track.
    fn sum_folders(&mut self) {
        if let Some(todo_files) = &self.todo_files {
            self.folders = todo_files.folder_progress(&self.counted);
        }
    }

    /// Hands the tree the rows of `paths` in every list, of the folders they
    /// lie in, and of Todos, with what they track now; every row when one of
    /// them goes to "Done" or comes back from there.
    fn show_counts(&mut self, host: &mut Host<AppState>, paths: &[String]) {
        if self.are_todo_rows_stale {
            self.show_rows(host);
            return;
        }
        let is_changed = |row: &&SideRow| match &row.key {
            RowKey::List(list) => *list == List::Todos,
            RowKey::File(folder) if !row.is_leaf => paths.iter().any(|path| is_in(path, folder)),
            RowKey::File(path) | RowKey::Todo(path) => paths.contains(path),
            _ => false,
        };
        keeping_its_place(host, |host| {
            for row in self.side_rows.iter().filter(is_changed) {
                host.ui.set_item(TREE.rows, &self.item(row)).expect("a row as `show_rows` hands it");
            }
        });
        self.show_totals(host);
    }

    /// Says `words` under the project's name; "" takes away what was said.
    fn say(&self, host: &mut Host<AppState>, words: &str) {
        ProjectPage::in_tree(host, |_, host| {
            host.ui.set_text(TREE.notice, words);
            host.ui.set_visible(TREE.notice, !words.is_empty());
        });
    }

    /// In Storvald's own sources, says how to run a change to them while
    /// updates come from another place. The window's page calls it when either
    /// changed.
    pub fn show_own_sources(&self, host: &mut Host<AppState>) {
        let is_unused: bool = host.app.own_sources.as_ref() == Some(&self.folder) && host.app.updates_from() != UpdatesFrom::LocalBuild;
        ProjectPage::in_tree(host, |_, host| host.ui.set_visible(TREE.own_sources, is_unused));
        self.show_needed(host);
    }

    /// What the project needs on the PC, the one it can do nothing without
    /// first.
    fn needed(&self, app: &AppState) -> &'static [Needed] {
        let builds_storvald: bool = app.own_sources.as_ref() == Some(&self.folder) && app.updates_from() == UpdatesFrom::LocalBuild;
        if builds_storvald { &[Needed::Git, Needed::ClaudeCode, Needed::RustForStorvald] } else { &[Needed::Git, Needed::ClaudeCode] }
    }

    /// Says under the project's name what of it is missing. The window's page
    /// calls it when a look ended.
    pub fn show_needed(&self, host: &mut Host<AppState>) {
        let needed: &'static [Needed] = self.needed(host.app);
        ProjectPage::in_tree(host, |_, host| needed::show_line(host, TREE.needed, needed));
    }

    /// Takes what the project's chats do now, the name Claude Code gave one,
    /// and the new conversation of one whose person began it anew (`/clear`).
    fn follow_chats(&mut self, host: &mut Host<AppState>) {
        let mut why_not: Option<String> = None;
        let mut is_kept_anew: bool = false;
        for chat in host.app.chats_of(&self.folder) {
            let Some(session) = self.sessions.iter_mut().find(|session| session.folder == chat.session) else { continue };
            let name: Option<String> = if session.name.is_none() { chat.name() } else { None };
            let conversation: Option<String> = chat.conversation_not_among(&session.conversations);
            if name.is_none() && conversation.is_none() {
                continue;
            }
            session.name = name.or(session.name.take());
            session.conversations.extend(conversation);
            is_kept_anew = true;
            why_not = session.write(&self.folder).err().or(why_not);
        }
        let chats: Vec<(String, &'static str)> = host.app.chats_of(&self.folder).filter_map(|chat| Some((chat.session.clone(), chat.status()?))).collect();
        if is_kept_anew || chats != self.chats {
            self.chats = chats;
            let in_use: Option<String> = self.file_in_use.as_deref().and_then(session_of_chat).map(str::to_string);
            let row_before: Option<RowKey> = in_use.as_deref().and_then(|session| self.row_of_session(session));
            self.show_rows(host);
            // Its tab has its name too, and says what it does.
            self.show_open_files(host);
            // The chat in use got a row, or another one: it is picked. One
            // that stays leaves the pick where the person put it.
            if let Some(session) = in_use
                && self.row_of_session(&session) != row_before
            {
                self.show_session_in_tree(host, &session);
            }
        }
        if let Some(why) = why_not {
            self.say(host, &why);
        }
    }

    /// Follows the sessions that run in the project, for as long as the
    /// person sees them: the page shows, or a pane of it elsewhere
    /// (`shows_elsewhere`), and "Working on" is open.
    fn follow_sessions(&mut self, host: &mut Host<AppState>) {
        if host.app.programs.is_none() {
            return;
        }
        let is_seen: bool = (self.is_in_view || self.shows_elsewhere(host)) && ProjectPage::is_open(host, &RowKey::List(List::WorkingOn));
        let Some(programs) = &host.app.programs else { return };
        if !is_seen {
            self.watch = None;
        } else {
            let watch: &SessionWatch = self.watch.get_or_insert_with(|| SessionWatch::start(programs.clone(), self.folder.clone(), host.app.claude_folder.clone(), host.waker()));
            if host.device.rest_secs() < 1.0 {
                watch.set_away(false);
            }
            if let Some(look) = watch.take() {
                self.take_look(host, look);
                // Its answer: it was installed since the last look.
                if host.app.missing.claude_code {
                    host.app.look_for_needed(false);
                }
            }
        }
    }

    /// Takes the terminals that were opened or have ended. The pane of one
    /// that ended plainly goes with it; one that ended with trouble keeps
    /// its pane, which says why.
    fn follow_terminals(&mut self, host: &mut Host<AppState>) {
        let asleep: usize = self.terminals.iter().filter(|terminal| terminal.is_asleep()).count();
        let has_woken: bool = std::mem::replace(&mut self.asleep_terminals, asleep) != asleep;
        let is_same: bool = host.app.terminals_of(&self.folder).map(|terminal| terminal.id).eq(self.terminals.iter().map(|terminal| terminal.id));
        if is_same && !has_woken {
            return;
        }
        let now: Vec<Arc<Terminal>> = host.app.terminals_of(&self.folder).cloned().collect();
        let before: Vec<Arc<Terminal>> = std::mem::replace(&mut self.terminals, now);
        let is_new = |id: u32| !before.iter().any(|terminal| terminal.id == id);
        // The one in use got its row: it is picked there.
        let picked: Option<String> = self.file_in_use.clone().filter(|path| terminal_of_path(path).is_some_and(is_new));
        for ended in before.iter().filter(|terminal| terminal.has_ended()) {
            // What ended is listed no more before Claude Code says so.
            self.live.retain(|session| Some(session.pid) != ended.pid());
            if let Some(session) = &ended.session {
                self.drop_unused(host, session);
            }
            let path: String = terminal_path(ended.id);
            let is_shown: bool = self.open_files.contains(&path);
            if is_shown && ended.run() == Run::Ended(String::new()) {
                self.close_pane(host, &path);
            }
            // Its pane, a guest in another project's page, goes the same way.
            if let Some(shown_in) = self.shown_in(&path).filter(|_| ended.run() == Run::Ended(String::new())) {
                self.close_guest(host, &path, &shown_in);
            }
            if !self.open_files.contains(&path) && self.shown_in(&path).is_none() {
                host.app.terminals.retain(|terminal| terminal.id != ended.id);
            }
        }
        self.show_rows(host);
        if let Some(path) = picked {
            self.show_in_tree(host, &path);
        }
        // Not only as Storvald ends: its programs outlive a crash of the window, and
        // the next one finds a terminal by what is kept of it alone.
        self.keep(host);
        host.app.write_tabs();
    }

    /// Drops the session in the folder `session`, which has ended, when there
    /// is nothing in it to go on with (`Session::was_used`): its row and its
    /// folder go.
    fn drop_unused(&mut self, host: &mut Host<AppState>, session: &str) {
        let Some(claude_folder) = &host.app.claude_folder else { return };
        if self.sessions.iter().any(|kept| kept.folder == session && !kept.was_used(&self.folder, claude_folder)) {
            self.drop_session(host, session);
        }
    }

    /// Takes the session in the folder `session` out of the project, with its
    /// folder.
    fn drop_session(&mut self, host: &mut Host<AppState>, session: &str) {
        let Some(at) = self.sessions.iter().position(|kept| kept.folder == session) else { return };
        let dropped: Session = self.sessions.remove(at);
        // An error: the OS keeps the folder, and the next start lists it.
        let _ = std::fs::remove_dir_all(dropped.path(&self.folder));
        let own: &Path = &self.folder;
        host.app.chats.retain(|chat| chat.project != own || chat.session != session);
        self.chats.retain(|(folder, _)| folder != session);
    }

    /// Takes the sessions that run now and the conversations there are, and
    /// keeps with the sessions Storvald started what Claude Code says of them:
    /// the name it gave one, and the new conversation of one whose person
    /// began it anew (`/clear`).
    ///
    /// The first answer says that `claude` is there: the project is set up
    /// for it.
    fn take_look(&mut self, host: &mut Host<AppState>, look: Look) {
        let Look { live, kept } = look;
        let mut why_not: Option<String> = None;
        for session in &mut self.sessions {
            let pid: Option<u32> = self.terminals.iter().find(|terminal| terminal.session.as_ref() == Some(&session.folder)).and_then(|terminal| terminal.pid());
            let Some(now) = live.iter().find(|live| Some(live.pid) == pid || session.conversations.contains(&live.id)) else { continue };
            let is_new: bool = !session.conversations.contains(&now.id);
            if is_new {
                session.conversations.push(now.id.clone());
            }
            let is_named: bool = session.name.is_none() && now.name.is_some();
            if is_named {
                session.name.clone_from(&now.name);
            }
            if (is_new || is_named) && let Err(why) = session.write(&self.folder) {
                why_not = Some(why);
            }
        }
        let in_use: Option<u32> = self.file_in_use.as_deref().and_then(terminal_of_path);
        let row_before: Option<RowKey> = in_use.and_then(|id| self.row_of_typed_claude(id));
        (self.live, self.kept) = (live, kept);
        for terminal in self.terminals.iter().filter(|terminal| terminal.session.is_none()) {
            terminal.note_typed_claude(self.row_of_typed_claude(terminal.id).is_some());
        }
        self.show_rows(host);
        // The person typed `claude` in the terminal in use, or that ended: its
        // row is another one now.
        if let Some(id) = in_use.filter(|id| self.row_of_typed_claude(*id) != row_before) {
            self.show_in_tree(host, &terminal_path(id));
        }
        if !self.is_set_up {
            self.is_set_up = true;
            self.set_up_for_claude(host, self.rows.is_empty());
        }
        if let Some(why) = why_not {
            self.say(host, &why);
        }
    }

    /// Sets the project up for Claude Code: asks, until it is answered,
    /// whether Claude's memory of it is kept inside; in a new project
    /// (`is_new`) it is, with no question.
    ///
    /// Gotcha: no file of the project changes until the memory is kept
    /// inside, `.gitignore` included: its line for Claude Code's settings of
    /// this PC comes with the memory (`keep_memory_inside`). Needed so opening
    /// a project shows no change in `git status` that nobody asked for
    /// (docs/todo-claude.md/CL33).
    fn set_up_for_claude(&mut self, host: &mut Host<AppState>, is_new: bool) {
        let is_first: bool = !host.app.settings.projects_set_up.contains(&self.folder);
        if is_first && let Err(why) = host.app.note_set_up(&self.folder, false) {
            self.say(host, &why);
        }
        if says_where_memory_is(&self.folder) || host.app.settings.memory_stays_outside.contains(&self.folder) {
            return;
        }
        if is_first && is_new {
            self.keep_memory(host);
        } else {
            ProjectPage::in_tree(host, |_, host| host.ui.set_visible(TREE.memory_question, true));
        }
    }

    /// Keeps Claude's memory inside the project, and says why when it cannot.
    fn keep_memory(&mut self, host: &mut Host<AppState>) {
        let Some(claude_folder) = host.app.claude_folder.clone() else { return };
        match keep_memory_inside(&self.folder, &claude_folder) {
            Ok(()) => _ = ProjectPage::in_tree(host, |_, host| host.ui.set_visible(TREE.memory_question, false)),
            Err(why) => self.say(host, &format!("Claude's memory stays where it is: {why}")),
        }
    }

    /// Starts a session in a chat. Claude Code names it after the first message.
    ///
    /// One in which nothing was said yet shows in its place: a second press on
    /// "+ New session" makes no second one.
    ///
    /// Returns the folder's name of the new one.
    fn start_session(&mut self, host: &mut Host<AppState>) -> Option<String> {
        if let Some(unused) = self.show_unused(host) {
            // Not "+ New session", which was pressed.
            self.show_session_in_tree(host, &unused);
            return None;
        }
        self.start_new_session(host)
    }

    /// `start_session` that makes one more, whatever is open.
    fn start_new_session(&mut self, host: &mut Host<AppState>) -> Option<String> {
        let started: Result<String, String> = self.make_chat_session(host);
        match &started {
            Ok(session) => {
                self.open_chat(host, session);
                self.keep_file(host, &chat_path(session));
            }
            Err(why) => self.say(host, why),
        }
        self.show_rows(host);
        started.ok()
    }

    /// Makes a session with a chat, whose pane is still to open. Its `claude`
    /// starts now, so the first message does not wait for it
    /// (`AppState::start_chat`).
    ///
    /// Returns the session's folder, or why there is none, in words for the
    /// person.
    fn make_chat_session(&mut self, host: &mut Host<AppState>) -> Result<String, String> {
        let session: Session = make_session(&self.folder, &stamp_now(), "", &new_session_id())?;
        self.sessions.insert(0, session.clone());
        if let Err(why) = self.start_chat_of(host, &session) {
            // Nothing ran in it.
            self.sessions.retain(|kept| kept.folder != session.folder);
            let _ = std::fs::remove_dir_all(session.path(&self.folder));
            return Err(why);
        }
        Ok(session.folder)
    }

    /// In a new project, starts the session that makes it, in a chat
    /// (`AppState::first_message`), and runs its program beside it. The project
    /// is set up for Claude first, as the new one it is: only its template is in
    /// it.
    ///
    /// Gotcha: only once the page's first rows are read. The sessions come with
    /// them, and one started before would not be among them.
    fn say_first_message(&mut self, host: &mut Host<AppState>) {
        let Some((_, message)) = host.app.first_message.take_if(|(project, _)| *project == self.folder) else { return };
        if !std::mem::replace(&mut self.is_set_up, true) {
            self.set_up_for_claude(host, true);
        }
        if let Some(session) = self.start_session(host) {
            host.app.chat(&self.folder, &session).say(message.as_str());
            self.run_live_beside(host, &chat_path(&session));
        }
    }

    /// Shows the open chat in which nothing was said, and no message is begun,
    /// and gives it the keyboard.
    ///
    /// Returns its folder's name; `None` when there is none.
    fn show_unused(&mut self, host: &mut Host<AppState>) -> Option<String> {
        let path: String = self.unused_chat_here(host).or_else(|| self.unused_guest_chat(host))?;
        let session: String = session_of_chat(&path)?.to_string();
        self.open_chat(host, &session);
        Some(session)
    }

    /// The path of a chat in this page in which nothing was said, and no message
    /// is begun.
    fn unused_chat_here(&self, host: &mut Host<AppState>) -> Option<String> {
        let mut chats = self.open_files.iter().filter(|path| session_of_chat(path).is_some());
        let unused: Option<&String> = chats.find(|path| {
            let mut is_unused: bool = false;
            if let Some((_, content)) = ProjectPage::box_of(host, path) {
                host.with_child_page(content, |chat: &mut ChatPage, host| is_unused = chat.is_unused(host));
            }
            is_unused
        });
        unused.cloned()
    }

    /// The path of a chat of this project in which nothing was said, and no
    /// message is begun, whose pane is a guest in another project's page.
    ///
    /// Needed by "+ New session": such a chat is shown where it is, and no
    /// second session starts beside it.
    fn unused_guest_chat(&self, host: &mut Host<AppState>) -> Option<String> {
        let chats = self.shown_elsewhere.iter().filter(|(path, _)| session_of_chat(path).is_some());
        let mut unused = chats.filter(|(path, shown_in)| {
            let guest: String = guest_path(&self.folder, path);
            let mut is_unused: bool = false;
            ProjectPage::with_project_page(host, shown_in, |_, host| {
                if let Some((_, content)) = ProjectPage::box_of(host, &guest) {
                    host.with_child_page(content, |chat: &mut ChatPage, host| is_unused = chat.is_unused(host));
                }
            });
            is_unused
        });
        unused.next().map(|(path, _)| path.clone())
    }

    /// Starts the chat of the new session `session`, with nothing said yet.
    ///
    /// Returns why there is none, in words for the person.
    fn start_chat_of(&mut self, host: &mut Host<AppState>, session: &Session) -> Result<(), String> {
        let file: PathBuf = self.folder.join(chat_path(&session.folder));
        std::fs::write(&file, "").map_err(|e| format!("{}: {e}", file.display()))?;
        let chat = host.app.chat(&self.folder, &session.folder);
        if let Err(why) = host.app.start_chat(&chat) {
            host.app.chats.retain(|kept| !Arc::ptr_eq(kept, &chat));
            return Err(why);
        }
        Ok(())
    }

    /// Opens the pane of the chat of the session in the folder `session`, or
    /// picks the one it has, and gives it the keyboard. A new pane is
    /// temporary, as a file's is: the next file or chat takes its place,
    /// unless something is typed in it or a double press keeps it.
    fn open_chat(&mut self, host: &mut Host<AppState>, session: &str) {
        let path: String = chat_path(session);
        self.open_file(host, path.clone());
        self.give_keyboard(host, &path);
    }

    /// Opens a terminal with `claude` for `session` (`AppState::open_session`).
    ///
    /// Returns why there is none, in words for the person.
    fn open_session(&mut self, host: &mut Host<AppState>, session: &Session) -> Result<(), String> {
        let terminal: Arc<Terminal> = host.app.open_session(&self.folder, session)?;
        self.show_terminal(host, terminal.id);
        Ok(())
    }

    /// Opens a terminal with the PC's own shell in the project's folder.
    fn open_shell(&mut self, host: &mut Host<AppState>) {
        let start: ProgramStart = shell_in(&self.folder);
        let title: String = start.program.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let terminal: Arc<Terminal> = host.app.open_terminal(&self.folder, Begin::with(start), &title, None);
        self.show_terminal(host, terminal.id);
    }

    /// Shows "Run" while the project says what runs it (`run_command`).
    fn show_run(&mut self, host: &mut Host<AppState>, command: Option<String>) {
        self.run_command = command;
        let has_command: bool = self.run_command.is_some();
        ProjectPage::in_tree(host, |_, host| host.ui.set_visible(TREE.run, has_command));
    }

    /// Runs the project: opens a terminal and types the command into its shell,
    /// as the person would. So the command shows, Up brings it back, and what
    /// went wrong stays to be read when the program is over.
    ///
    /// The terminal of the last press closes first, with what runs in it: the
    /// person changed something and wants to see it.
    fn run(&mut self, host: &mut Host<AppState>) {
        let Some(command) = self.run_command.clone() else { return };
        if let Some(before) = self.terminals.iter().find(|terminal| Some(terminal.id) == self.run_terminal && !terminal.has_ended()) {
            before.close();
        }
        let terminal: Arc<Terminal> = host.app.open_terminal(&self.folder, Begin::with(shell_in(&self.folder)), &command, None);
        terminal.type_line(&command);
        self.run_terminal = Some(terminal.id);
        self.show_terminal(host, terminal.id);
    }

    /// What "Run live" says now. `None`: the project has no program for it, and
    /// none that still runs.
    fn live_line_now(&self, host: &Host<AppState>) -> Option<LiveLine> {
        let run = host.app.live_run(&self.folder);
        if run.is_none() && (self.live_programs.all.is_empty() || host.app.programs.is_none()) {
            return None;
        }
        let of_run: Option<LiveLine> = run.filter(|run| !run.borrow().is_asleep()).map(|run| LiveLine::of(&run.borrow()));
        Some(of_run.or_else(|| host.app.quiet_build(&self.folder)?.line()).unwrap_or_default())
    }

    /// Has "Run live" say what the program does now.
    ///
    /// Needed beside `show_rows`: while crates are built it says another count
    /// many times a second, in one row of thousands.
    fn follow_live_run(&mut self, host: &mut Host<AppState>) {
        host.app.build_quietly(&self.folder, &self.live_programs);
        let now: Option<LiveLine> = self.live_line_now(host);
        if now == self.live_line {
            return;
        }
        self.live_line = now;
        let row: Option<&mut SideRow> = self.side_rows.iter_mut().find(|row| row.key == RowKey::LiveRun);
        let Some((row, line)) = row.zip(self.live_line.as_ref()) else { return self.show_rows(host) };
        row.show_live_line(line);
        let item: Item = item_of(row, None, 0);
        ProjectPage::in_tree(host, |_, host| host.ui.set_item(TREE.rows, &item).expect("a row as `show_rows` hands it"));
    }

    /// Picks the pane of the project's program that runs live, or opens it. "Run"
    /// in there runs the program.
    fn open_live(&mut self, host: &mut Host<AppState>) {
        if self.live_programs.all.is_empty() {
            return;
        }
        host.app.open_live_run(&self.folder, &self.live_programs);
        self.open_file(host, LIVE_PATH.to_string());
        self.keep_file(host, LIVE_PATH);
        self.give_keyboard(host, LIVE_PATH);
    }

    /// Runs the program of a project that was just made, in a pane beside the
    /// chat at `chat`, which keeps the keyboard. So the person sees that its
    /// crates are built, and then the app change as Claude works.
    fn run_live_beside(&mut self, host: &mut Host<AppState>, chat: &str) {
        if self.live_programs.all.is_empty() || self.open_files.iter().any(|path| path == LIVE_PATH) || self.shown_in(LIVE_PATH).is_some() {
            return;
        }
        self.start_live(host);
        self.open_files.push(LIVE_PATH.to_string());
        self.show_open_files(host);
        self.move_beside(host, LIVE_PATH, chat);
        self.show_file_pages(host, false);
        host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::from(chat)));
    }

    /// Moves the pane of `path` into a new group of tabs beside `beside`: at the
    /// right of a chat, at that of another pane where the room is wide enough
    /// (`move_pane_beside`).
    ///
    /// Needed so what a chat leads to is read beside it: a chat is written down
    /// the page, and under it both would show a few lines.
    fn move_beside(&self, host: &mut Host<AppState>, path: &str, beside: &str) {
        let is_chat: bool = matches!(PaneKind::of(project_and_path(beside, &self.folder).1), PaneKind::Chat(_));
        let Some((beside, _)) = ProjectPage::box_of(host, beside) else { return };
        match ProjectPage::box_of(host, path) {
            Some((pane, _)) if is_chat => {
                host.ui.move_pane_beside(pane, beside, Side::Right);
            }
            _ => ProjectPage::move_pane_beside(host, path, beside),
        }
    }

    /// Moves the pane of `path` into a new group of tabs at the right of the pane
    /// `beside`, which may be the tree's, or under it in a room that is higher
    /// than wide.
    fn move_pane_beside(host: &mut Host<AppState>, path: &str, beside: NodeId) {
        if let Some((pane, _)) = ProjectPage::box_of(host, path) {
            // The chat of a new project has no place on the screen yet.
            let is_wide: bool = host.ui.layout().and_then(|layout| layout.try_rect(beside)).is_none_or(|room| room.w >= room.h);
            host.ui.move_pane_beside(pane, beside, if is_wide { Side::Right } else { Side::Bottom });
        }
    }

    /// Starts the live run of the project's program, or the one that is asleep.
    /// Where the person has to pick one first, its pane asks for that.
    pub fn start_live(&self, host: &mut Host<AppState>) {
        match self.live_programs.to_run(host.app.settings.picked_program(&self.folder)).cloned() {
            Some(program) => host.app.start_live_run(&self.folder, program),
            None => host.app.open_live_run(&self.folder, &self.live_programs),
        }
        host.app.note_live_programs(&self.folder, &self.live_programs);
    }

    fn set_live_programs(&mut self, host: &Host<AppState>, programs: LivePrograms) {
        self.live_programs = Rc::new(programs);
        host.app.note_live_programs(&self.folder, &self.live_programs);
    }

    /// Opens a terminal that builds Storvald as its own build does
    /// (`own_build`): its errors show there in color, each with a link to its
    /// line.
    pub fn open_own_build(&mut self, host: &mut Host<AppState>) {
        let start: ProgramStart = crate::own_build::start_in_terminal(&self.folder);
        let terminal: Arc<Terminal> = host.app.open_terminal(&self.folder, Begin::with(start), "cargo build", None);
        self.show_terminal(host, terminal.id);
    }

    /// Opens the pane of the terminal with the number `id`, or picks the one
    /// it has, and gives it the keyboard.
    fn show_terminal(&mut self, host: &mut Host<AppState>, id: u32) {
        let path: String = terminal_path(id);
        self.open_file(host, path.clone());
        self.keep_file(host, &path);
        self.give_keyboard(host, &path);
    }

    /// Gives the keyboard back to the file, chat or terminal in use.
    ///
    /// Needed by the window's page, whose question took it.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        if let Some(path) = self.file_in_use.clone() {
            self.give_keyboard(host, &path);
        }
    }

    /// The pane of the terminal with the number `id` goes. One at rest ends
    /// with it; one at work goes on with its row, and a press there shows it
    /// again.
    fn leave_terminal(&self, host: &mut Host<AppState>, id: u32) {
        if let Some(terminal) = self.terminals.iter().find(|terminal| terminal.id == id)
            && self.is_at_rest(host, terminal)
        {
            terminal.close();
        }
        // One that ended before has said why.
        host.app.terminals.retain(|terminal| terminal.id != id || !terminal.has_ended());
    }

    /// Whether nothing is lost when the program in `terminal` ends now: a
    /// shell with no command at work, or a `claude` that waits for the next
    /// message, or in which nothing was said. While nobody follows the
    /// sessions (`follow_sessions`), a `claude` counts as at work.
    fn is_at_rest(&self, host: &Host<AppState>, terminal: &Terminal) -> bool {
        let Some(pid) = terminal.pid() else { return true };
        let waits: bool = self.watch.is_some() && self.live.iter().any(|live| live.is_in(pid) && live.status == "idle");
        let Some(session) = &terminal.session else {
            return waits || host.app.programs.as_ref().is_none_or(|programs| !programs.has_started_any(pid));
        };
        let was_used: bool = host.app.claude_folder.as_ref().is_none_or(|claude_folder| self.sessions.iter().any(|kept| kept.folder == *session && kept.was_used(&self.folder, claude_folder)));
        !was_used || waits
    }

    /// The terminal that was opened for the session in the folder `session`.
    fn terminal_for(&self, session: &str) -> Option<u32> {
        self.terminals.iter().find(|terminal| terminal.session.as_deref() == Some(session)).map(|terminal| terminal.id)
    }

    /// The terminal here that the session of Claude Code `live` runs in: one
    /// that was opened for it, or one whose shell the person typed `claude`
    /// into.
    fn terminal_of(&self, live: &LiveSession) -> Option<u32> {
        self.terminals.iter().find(|terminal| terminal.pid().is_some_and(|pid| live.is_in(pid))).map(|terminal| terminal.id)
    }

    /// The row of the session that runs in the terminal with the number `id`
    /// because the person typed `claude` into its shell.
    fn row_of_typed_claude(&self, id: u32) -> Option<RowKey> {
        let terminal: &Arc<Terminal> = self.terminals.iter().find(|terminal| terminal.id == id && terminal.session.is_none())?;
        let pid: u32 = terminal.pid().filter(|_| !terminal.has_ended())?;
        self.live.iter().find(|live| live.is_in(pid)).map(|live| RowKey::Session(live.id.clone()))
    }

    /// Brings the window of the program with the id `pid` to the front, or
    /// the editor's it runs in, or says that it found none. `title`: what its
    /// row says; `runs_in`: what it runs in.
    fn show_program(&self, host: &mut Host<AppState>, pid: u32, title: &str, runs_in: &str) {
        if !host.app.programs.as_ref().is_some_and(|programs| programs.show_window(pid, &self.folder)) {
            self.say(host, &format!("\u{201C}{title}\u{201D} is open in {runs_in}, and Storvald does not find its window."));
        }
    }

    /// Opens the conversation `id`, which was held elsewhere, as a chat here:
    /// what was said at its end shows, and the next message goes on with it.
    /// Until something is typed there, the session made for it is for a look
    /// (`made_for_a_look`).
    fn open_conversation(&mut self, host: &mut Host<AppState>, id: &str) {
        let Some(kept) = self.kept.iter().find(|kept| kept.id == id).cloned() else { return };
        // Its file, empty, says that it is a chat; the chat fills it
        // (`Chat::load`).
        let made: Result<Session, String> = make_session(&self.folder, &kept.stamp(), kept.name.as_deref().unwrap_or_default(), id).and_then(|session| {
            let file: PathBuf = self.folder.join(chat_path(&session.folder));
            std::fs::write(&file, "").map_err(|e| format!("{}: {e}", file.display()))?;
            Ok(session)
        });
        match made {
            Ok(session) => {
                let folder: String = session.folder.clone();
                self.sessions.push(session);
                self.sessions.sort_by(|a, b| b.folder.cmp(&a.folder));
                self.made_for_a_look.push(folder.clone());
                self.open_chat(host, &folder);
                self.show_rows(host);
                self.show_session_in_tree(host, &folder);
            }
            Err(why) => self.say(host, &why),
        }
    }

    /// A press on a session's row: the pane of its chat or of its terminal
    /// here shows; the window of one that runs elsewhere comes to the front;
    /// and one that has ended goes on from where it was left.
    fn show_session(&mut self, host: &mut Host<AppState>, key: &RowKey) {
        if let RowKey::Conversation(id) = key {
            // Looked at already: its chat is open.
            match self.sessions.iter().find(|session| session.conversations.contains(id)).map(|session| session.folder.clone()) {
                Some(session) => self.open_chat(host, &session),
                None => self.open_conversation(host, id),
            }
            return;
        }
        let elsewhere: Option<LiveSession> = if let RowKey::Session(id) = key { self.live.iter().find(|live| live.id == *id && live.runs_in != RunsIn::Storvald).cloned() } else { None };
        let session = self.sessions.iter().find(|session| match key {
            RowKey::Session(id) => session.conversations.contains(id),
            RowKey::EarlierSession(folder) => session.folder == *folder,
            _ => false,
        });
        let is_held_here: bool = session.is_some_and(|session| self.chats.iter().any(|(folder, _)| *folder == session.folder));
        if let Some(session) = session.filter(|session| session.chat(&self.folder).is_some() && (elsewhere.is_none() || is_held_here)) {
            let session: String = session.folder.clone();
            self.open_chat(host, &session);
            return;
        }
        let title: String = self.side_rows.iter().find(|row| row.key == *key).map(|row| row.title.clone()).unwrap_or_default();
        match key {
            RowKey::Session(id) => {
                let live: Option<LiveSession> = self.live.iter().find(|live| live.id == *id).cloned();
                // Claude Code may not list it yet.
                let started_for_it: Option<u32> = session.and_then(|session| self.terminal_for(&session.folder));
                if let Some(terminal) = started_for_it.or_else(|| self.terminal_of(live.as_ref()?)) {
                    self.show_terminal(host, terminal);
                } else if let Some(live) = live {
                    self.show_program(host, live.pid, &title, live.runs_in.name());
                }
            }
            RowKey::EarlierSession(folder) => {
                let Some(session) = self.sessions.iter().find(|session| session.folder == *folder).cloned() else { return };
                // Its terminal came back, and no pane has shown it yet.
                if let Some(terminal) = self.terminal_for(&session.folder) {
                    self.show_terminal(host, terminal);
                    return;
                }
                if let Err(why) = self.open_session(host, &session) {
                    self.say(host, &why);
                }
            }
            _ => {}
        }
    }

    /// Says beside the project's name how much of all of it is done, and in
    /// each open file's pane what that one tracks.
    fn show_totals(&mut self, host: &mut Host<AppState>) {
        let percent: String = percent_text(self.progress(""));
        ProjectPage::in_tree(host, |_, host| host.ui.set_text(TREE.project_percent, &percent));
        self.show_open_files(host);
    }

    /// Shows the folders beside the files' names on their tabs, or takes them
    /// away, as the settings say now ("Folder names in tabs").
    pub fn show_folder_names(&mut self, host: &mut Host<AppState>) {
        let shows: bool = host.app.settings.shows_folder_names_in_tabs;
        if std::mem::replace(&mut self.shows_folder_names, shows) != shows {
            self.show_open_files(host);
        }
    }

    /// The open files, by their paths, in the order they were opened.
    pub fn open_files(&self) -> &[String] {
        &self.open_files
    }

    /// Whether Claude works in one of the panes here, guests too: in a chat, or
    /// in a session in a terminal.
    ///
    /// Needed for the ring on the project's tab (`ShellPage`), also while the
    /// project does not show: `chats` is what the page knew when it did.
    pub fn has_claude_at_work(&self, app: &AppState) -> bool {
        self.open_files.iter().any(|path| {
            let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
            match PaneKind::of(own) {
                PaneKind::Chat(session) => app.chats_of(of).any(|chat| chat.session == session && chat.status() == Some(BUSY)),
                PaneKind::Terminal(id) => app.terminals.iter().any(|terminal| terminal.id == id && terminal.is_claude_at_work()),
                _ => false,
            }
        })
    }

    /// The open files that were looked at, not kept: the next file takes the
    /// place of the one in its group of tabs.
    pub fn temporary_files(&self) -> &[String] {
        &self.temporary_files
    }

    /// Hands the Dock a pane for each open file.
    fn show_open_files(&mut self, host: &mut Host<AppState>) {
        // A file that opens again shows its page as the settings say then.
        self.files_without_preview.retain(|path| self.open_files.contains(path));
        // Panes of several projects lie here: every tab says its project.
        let is_mixed: bool = !self.guests.is_empty();
        // A chat and a terminal are called by their session: no name of theirs
        // is a file's.
        let files: Vec<(&Path, &str)> = self.open_files.iter().map(|path| project_and_path(path, &self.folder)).filter(|(_, own)| PaneKind::of(own) == PaneKind::File).collect();
        let items: Vec<Item> = self
            .open_files
            .iter()
            .map(|path| {
                // The project the pane is of, and its path there.
                let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
                let look: PaneLook = self.guests.get(path).cloned().unwrap_or_else(|| self.look_of(host, path));
                // The pane of a chat or of a terminal has no line for a
                // path: nobody looks for that file.
                let is_file: bool = PaneKind::of(own) == PaneKind::File;
                let path_line: &str = if is_file { "visible" } else { "gone" };
                // Small beside the name on the tab.
                let folder: &str = if is_file {
                    let of_project: Vec<&str> = files.iter().filter(|(other, _)| *other == of).map(|(_, own)| *own).collect();
                    folder_beside(own, &of_project, self.shows_folder_names)
                } else {
                    ""
                };
                let folder: String = match (is_mixed, folder) {
                    (false, folder) => folder.to_string(),
                    (true, "") => look.project.clone(),
                    (true, folder) => format!("{}/{folder}", look.project),
                };
                let folder_shows: &str = if folder.is_empty() { "gone" } else { "visible" };
                // A file Storvald carries lies nowhere the person could go.
                let carried: Option<String> = carried_words(own, self.ai_files.beside.iter().any(|(file, _)| file == own));
                let copy_shows: &str = if carried.is_some() { "gone" } else { "visible" };
                let wrap_shows: &str = if self.files_of_lines.contains(path) { "visible" } else { "gone" };
                let preview_shows: &str = if is_gogo(own) && self.files_of_lines.contains(path) { "visible" } else { "gone" };
                let is_previewed: bool = !self.files_without_preview.contains(path);
                // A dot, until what was typed is on the disk.
                let (saved, not_saved): (&str, &str) = if self.unsaved_shown.contains(path) { ("gone", "visible") } else { ("visible", "gone") };
                let mut fields: Vec<(String, ItemValue)> = vec![("path".to_string(), ItemValue::Str(path.clone())), ("name".to_string(), ItemValue::Str(look.title)), ("folder".to_string(), ItemValue::Str(folder)), ("folder_shows".to_string(), ItemValue::Str(folder_shows.to_string())), ("path_line".to_string(), ItemValue::Str(path_line.to_string())), ("place".to_string(), ItemValue::Str(carried.unwrap_or_else(|| own.to_string()))), ("copy_shows".to_string(), ItemValue::Str(copy_shows.to_string())), ("wrap_shows".to_string(), ItemValue::Str(wrap_shows.to_string())), ("is_wrapped".to_string(), ItemValue::Bool(self.is_wrap_lit)), ("preview_shows".to_string(), ItemValue::Str(preview_shows.to_string())), ("is_previewed".to_string(), ItemValue::Bool(is_previewed)), ("icon".to_string(), ItemValue::Picture(look.icon)), ("saved".to_string(), ItemValue::Str(saved.to_string())), ("not_saved".to_string(), ItemValue::Str(not_saved.to_string())), ("items".to_string(), ItemValue::Str(look.progress)), ("is_temporary".to_string(), ItemValue::Bool(self.temporary_files.contains(path)))];
                fields.extend(icon_or_sign(look.does));
                Item::Record(fields)
            })
            .collect();
        host.ui.set_items(NAMES.open_files, &items).expect("each open file has a path of its own");
        let panes: Vec<NodeId> = host.ui.rows(NAMES.open_files);
        // Another project's tree keeps its width as this project's own does.
        for (path, pane) in self.open_files.iter().zip(&panes) {
            if is_tree(path) {
                host.ui.keep_pane_width(*pane);
            }
        }
        self.tree_button.panes = std::iter::once(NAMES.side_pane).chain(panes).collect();
        // The tab of the pane "Project" is no row of them.
        let name_on_tab: String = if is_mixed { project_name(&self.folder) } else { String::new() };
        host.ui.set_theme_text(Theme::ProjectName, &name_on_tab);
        self.tell_looks(host);
        // Before the first rows nothing says which lists have them.
        if self.left.is_none() && self.open_elsewhere(&self.side_rows) != self.files_elsewhere {
            self.show_rows(host);
        }
    }

    /// What the tab of this project's pane at `path` says: the title of a
    /// chat, a terminal, what runs live or "Create" (`None` for a file, whose tab says
    /// its name), and its icon.
    fn tab_of(&self, host: &Host<AppState>, path: &str) -> (Option<String>, ImageKey) {
        let name: &str = path.rsplit('/').next().unwrap_or(path);
        let terminal: Option<&Arc<Terminal>> = terminal_of_path(path).and_then(|id| host.app.terminals.iter().find(|terminal| terminal.id == id));
        let is_live: bool = PaneKind::of(path) == PaneKind::Live;
        let icon: ImageKey = match terminal {
            Some(_) => icons::TERMINAL,
            None if is_live => icons::LIVE,
            None if path == CREATE_PATH => icons::CREATE,
            None => icon_of(name, true, self.progress(path)),
        };
        // The tab of a chat or of a terminal says what its session is
        // called.
        let session: Option<&str> = session_of_chat(path).or_else(|| terminal?.session.as_deref());
        let runs = |folder: &str| terminal.is_some_and(|terminal| !terminal.is_asleep()) || host.app.chats_of(&self.folder).any(|chat| chat.session == folder && chat.is_running());
        let title_of = |folder: &str| self.sessions.iter().find(|session| session.folder == folder).map_or_else(|| folder.to_string(), if runs(folder) { Session::title_while_it_runs } else { Session::title });
        let title: Option<String> = session.map(title_of).or_else(|| Some(terminal?.title.clone())).or_else(|| is_live.then(|| RUN_LIVE.to_string())).or_else(|| (path == CREATE_PATH).then(|| "Create".to_string()));
        (title, icon)
    }

    /// What the tab of this project's pane at `path` says, here and where
    /// the pane is a guest.
    fn look_of(&self, host: &Host<AppState>, path: &str) -> PaneLook {
        let project: String = project_name(&self.folder);
        if path == TREE_PATH {
            return PaneLook { title: "Project".to_string(), icon: icons::FOLDER, does: None, project, progress: String::new() };
        }
        let (title, icon): (Option<String>, ImageKey) = self.tab_of(host, path);
        let progress: String = self.progress(path).map(|progress| format!("{}%: {}", progress.percent(), progress.in_full())).unwrap_or_default();
        let does: Option<SessionDoes> = session_of_chat(path).and_then(|session| self.chats.iter().find(|(chat, _)| chat == session)).and_then(|(_, status)| SessionDoes::of_word(status));
        PaneLook { title: title.unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_string()), icon, does, project, progress }
    }

    /// What the tab of the guest at `path` says, as the page of its own
    /// project does; one with no page yet as far as Storvald's state knows.
    /// That page says the rest once it is made (`tell_looks`).
    fn ask_for_look(&self, host: &mut Host<AppState>, path: &str) -> PaneLook {
        let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
        let mut look: Option<PaneLook> = None;
        ProjectPage::with_project_page(host, of, |page, host| look = Some(page.look_of(host, own)));
        look.unwrap_or_else(|| ProjectPage::new(OpenProject::new(of.to_path_buf())).look_of(host, own))
    }

    /// Whether the pane at `path` of the project in `of`, open when Storvald
    /// was closed, opens again: the page it lies in and its own project's ask
    /// the same.
    ///
    /// Gotcha: a file that is gone closes once the thread that reads the rows
    /// says so (`close_gone`). Not a chat: its page would begin anew. Nor a
    /// terminal, whose pane may have said why its program ended. What ran live
    /// ended with Storvald: its pane has "Run".
    fn is_pane_there(app: &AppState, of: &Path, path: &str) -> bool {
        match PaneKind::of(path) {
            PaneKind::Terminal(id) => app.terminals.iter().any(|terminal| terminal.id == id && terminal.project == of),
            PaneKind::Chat(_) => of.join(path).is_file(),
            PaneKind::File | PaneKind::Tree | PaneKind::Create => true,
            PaneKind::Live => app.programs.is_some(),
            // Its project closed, it closed with it.
            PaneKind::Guest { path, project } => app.tabs.project(Path::new(project)).is_some() && ProjectPage::is_pane_there(app, Path::new(project), path),
        }
    }

    /// Tells each page that shows a pane of this project as a guest what the
    /// pane's tab says now: a terminal's title changes with its session, a
    /// tracker's items as it is saved.
    fn tell_looks(&self, host: &mut Host<AppState>) {
        for (path, shown_in) in &self.shown_elsewhere {
            let (look, guest): (PaneLook, String) = (self.look_of(host, path), guest_path(&self.folder, path));
            ProjectPage::with_project_page(host, shown_in, |page, host| {
                if page.guests.get(&guest).is_some_and(|before| *before != look) {
                    page.guests.insert(guest, look);
                    page.show_open_files(host);
                }
            });
        }
    }

    /// The path this page has for the pane at `path` of the project in `of`:
    /// `path` for its own project's, else `guest_path`.
    ///
    /// Needed where a pane's page asks this one for something: the pane may
    /// be a guest here, and names its own project's files.
    pub(crate) fn path_here(&self, of: &Path, path: &str) -> String {
        if of == self.folder { path.to_string() } else { guest_path(of, path) }
    }

    /// Calls `call` with the page of this project's file at `path`, or of a
    /// guest's here, wherever its pane is.
    ///
    /// Returns false when `call` did not run: the pane has no page yet.
    fn with_file_page(&self, host: &mut Host<AppState>, path: &str, call: impl FnOnce(&mut FilePage, &mut Host<AppState>)) -> bool {
        if let Some((_, content)) = ProjectPage::box_of(host, path) {
            return host.with_child_page(content, call);
        }
        let Some(shown_in) = self.shown_in(path) else { return false };
        let guest: String = guest_path(&self.folder, path);
        let mut did_run: bool = false;
        ProjectPage::with_project_page(host, &shown_in, |_, host| did_run = ProjectPage::box_of(host, &guest).is_some_and(|(_, content)| host.with_child_page(content, call)));
        did_run
    }

    /// The folder of the project in whose page this project's pane at
    /// `path` shows as a guest. `None`: its pane is here, or it has none.
    fn shown_in(&self, path: &str) -> Option<PathBuf> {
        self.shown_elsewhere.iter().find(|(shown, _)| shown == path).map(|(_, folder)| folder.clone())
    }

    /// Shows this project's pane at `path` where it is a guest, in the page
    /// of the project in `shown_in`: the pane's tab there is picked and takes
    /// the keyboard. That project's tab is picked first, unless the pane is
    /// in a window of its own, which shows whatever tab is picked: that
    /// window comes to the front.
    fn show_guest(&self, host: &mut Host<AppState>, path: &str, shown_in: &Path) {
        ProjectPage::show_pane(host, shown_in, &guest_path(&self.folder, path));
    }

    /// Shows the pane at `pane` of the page of the project in `shown_in`
    /// (`show_guest`).
    fn show_pane(host: &mut Host<AppState>, shown_in: &Path, pane: &str) {
        let mut is_in_own_window: bool = false;
        ProjectPage::with_project_page(host, shown_in, |_, host| {
            is_in_own_window = ProjectPage::box_of(host, pane).is_some_and(|(pane, _)| host.ui.runtime.pane_window_of(&host.ui.page, pane).is_some());
        });
        if !is_in_own_window {
            host.with_every_page(|shell: &mut ShellPage, host| shell.show_project(host, shown_in));
        }
        ProjectPage::with_project_page(host, shown_in, |page, host| {
            host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::from(pane)));
            page.give_keyboard(host, pane);
            ProjectPage::bring_window_to_front(host, pane);
        });
    }

    /// Closes this project's pane at `path` where it is a guest, in the page
    /// of the project in `shown_in`, and what goes with its pane here
    /// (`leave_guest`).
    pub(super) fn close_guest(&mut self, host: &mut Host<AppState>, path: &str, shown_in: &Path) {
        self.shown_elsewhere.retain(|(shown, _)| shown != path);
        let guest: String = guest_path(&self.folder, path);
        ProjectPage::with_project_page(host, shown_in, |page, host| page.close_pane(host, &guest));
        // That page could not tell this one, whose function runs.
        self.leave_guest(host, path);
    }

    /// The pane at `path` of this project, a guest in another project's
    /// page, was closed there (`leave_guest`).
    fn guest_closed(&mut self, host: &mut Host<AppState>, path: &str) {
        self.shown_elsewhere.retain(|(shown, _)| shown != path);
        self.leave_guest(host, path);
        self.follow_terminals(host);
    }

    /// What goes with this project's pane at `path` when the pane closes
    /// where it is a guest, as when it closes here: a terminal at rest ends,
    /// and so does the program that runs live; a chat in which nothing was
    /// said goes with its session.
    fn leave_guest(&mut self, host: &mut Host<AppState>, path: &str) {
        match PaneKind::of(path) {
            PaneKind::Terminal(id) => self.leave_terminal(host, id),
            PaneKind::Live => host.app.end_live_run(&self.folder),
            PaneKind::Chat(session) => self.leave_chat(host, session),
            PaneKind::Tree => self.take_tree_home(host),
            _ => {}
        }
    }

    /// The tree, which was a guest in another project's page, is in its own
    /// pane again, and the pane shows: with a page made anew, the rows open
    /// that were open where it was.
    ///
    /// Needed when the tree's tab closes there, or that project's tab: the
    /// page that showed the tree goes with its box.
    fn take_tree_home(&mut self, host: &mut Host<AppState>) {
        let (home, start): (ChildPageBoxId, TreeStart) = self.tree_start(host);
        host.nav.show_child_page(NAMES.tree, TREE_KEY, move || ProjectTreePage::new(home, start));
        ProjectPage::set_tree_shown(host, true);
    }

    /// What a page of this project's tree is made with: the box here it is
    /// of, and what it shows from its start, with the rows open that the
    /// tree's page has open now, or had when the project was left.
    fn tree_start(&self, host: &mut Host<AppState>) -> (ChildPageBoxId, TreeStart) {
        let open: Vec<ItemKey> = ProjectPage::in_tree(host, |_, host| host.ui.opened_keys(TREE.lists).to_vec()).unwrap_or_else(|| self.open_rows_left.clone());
        (host.child_page_box_id(NAMES.tree), TreeStart { name: project_name(&self.folder), path: self.folder.display().to_string(), open })
    }

    /// The pane at `path` of this project shows as a guest in the page of
    /// the project in `shown_in` from now on.
    fn note_guest_shown_in(&mut self, path: &str, shown_in: &Path) {
        self.shown_elsewhere.retain(|(shown, _)| shown != path);
        self.shown_elsewhere.push((path.to_string(), shown_in.to_path_buf()));
    }

    /// Takes back the pane at `path` of this project, a guest in a page
    /// that is closing: it opens here again, with a page made anew, a
    /// `.gogo` file with its page beside its text as it was there
    /// (`shows_preview`).
    fn take_guest_back(&mut self, host: &mut Host<AppState>, path: &str, shows_preview: bool) {
        self.shown_elsewhere.retain(|(shown, _)| shown != path);
        if path == TREE_PATH {
            return self.take_tree_home(host);
        }
        if !self.open_files.iter().any(|open| open == path) {
            self.open_files.push(path.to_string());
            self.note_preview(host, path.to_string(), shows_preview);
        }
    }

    /// The open files that no list has a row of, when `rows` are those of the
    /// lists but Files: those whose panes are in another project's page too.
    fn open_elsewhere(&self, rows: &[SideRow]) -> Vec<String> {
        let is_elsewhere = |path: &&String| PaneKind::of(path) == PaneKind::File && !is_carried(path) && (Path::new(path).is_absolute() || is_in(path, LEFT_OUT)) && !rows.iter().any(|row| matches!(&row.key, RowKey::AiFile(file) if file == *path));
        self.open_files.iter().chain(self.shown_elsewhere.iter().map(|(path, _)| path)).filter(is_elsewhere).cloned().collect()
    }

    /// Gives each pane that shows and has no page yet its file's page. While
    /// another tab is picked, that is a pane in a window of its own.
    ///
    /// Needed at the page's start and at each frame, not when a file opens:
    /// a page is made when its pane first shows, so a start with twenty
    /// files open makes one. A pane comes to show in many ways: its tab is
    /// picked, the one before it is closed or dragged away.
    ///
    /// `is_start`: before the page's first frame (`FilePage::with_others`).
    fn show_file_pages(&mut self, host: &mut Host<AppState>, is_start: bool) {
        self.follow_dues(host);
        for path in &self.open_files {
            if self.files_with_page.contains(path) {
                continue;
            }
            if let Some(content) = ProjectPage::box_of(host, path).filter(|(pane, _)| host.ui.is_pane_shown(*pane) && (self.is_in_view || host.ui.runtime.pane_window_of(&host.ui.page, *pane).is_some())).map(|(_, content)| content) {
                // The project the pane is of, and its path there. A page
                // that came with its pane is in the box, and none is made.
                let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
                let (folder, file): (PathBuf, String) = (of.to_path_buf(), own.to_string());
                let is_keyboard_due: bool = self.keyboard_due.take_if(|due| due == path).is_some();
                match PaneKind::of(own) {
                    PaneKind::Terminal(id) => {
                        let Some(terminal) = host.app.terminals.iter().find(|terminal| terminal.id == id).cloned() else { continue };
                        host.nav.show_child_page(content, path.clone(), move || TerminalPage::new(terminal, is_keyboard_due));
                    }
                    PaneKind::Live => {
                        // A guest's comes with the page of its own project.
                        let Some(run) = host.app.live_run(of) else { continue };
                        host.nav.show_child_page(content, path.clone(), move || LivePage::new(run, is_keyboard_due));
                    }
                    PaneKind::Chat(session) => {
                        let session: String = session.to_string();
                        host.nav.show_child_page(content, path.clone(), move || ChatPage::new(folder, session, is_keyboard_due));
                    }
                    PaneKind::Create => {
                        let left: CreateLeft = self.create_left(host, of);
                        host.nav.show_child_page(content, path.clone(), move || CreatePage::new(folder, left, is_keyboard_due));
                    }
                    // A guest's: this page writes the pane of its own.
                    PaneKind::Tree => {
                        let mut start: Option<(ChildPageBoxId, TreeStart)> = None;
                        ProjectPage::with_project_page(host, of, |page, host| start = Some(page.tree_start(host)));
                        let Some((home, start)) = start else { continue };
                        host.nav.show_child_page(content, path.clone(), move || ProjectTreePage::new(home, start));
                    }
                    PaneKind::File => {
                        let line: Option<PlaceToShow> = if self.files_moved.contains(path) { None } else { self.line_due.take_if(|(due, _)| due == path).map(|(_, line)| line) };
                        let is_typing_due: bool = self.typing_due.take_if(|due| due == path).is_some();
                        let place: Option<PlaceLeft> = self.places_due.iter().position(|(due, _)| due == path).map(|at| self.places_due.swap_remove(at).1);
                        let shows_preview: bool = !self.files_without_preview.contains(path);
                        host.nav.show_child_page(content, path.clone(), move || FilePage::new(folder, file).showing(line).at_place(place).with_keyboard(is_keyboard_due).to_type_in(is_typing_due).with_others(is_start).with_preview(shows_preview));
                    }
                    // No path in a project is a guest's.
                    PaneKind::Guest { .. } => {}
                }
                self.files_with_page.insert(path.clone());
                self.files_moved.remove(path);
            }
        }
    }

    /// Gives a page that is in its box by now what waited for it: the line
    /// to show, and the keyboard.
    ///
    /// Needed for a page that came with its pane from another project's
    /// page: it is made already, so nothing can be handed to it as it is
    /// made, and its box shows it one frame later.
    fn follow_dues(&mut self, host: &mut Host<AppState>) {
        if let Some((path, line)) = self.line_due.take_if(|(path, _)| self.files_with_page.contains(path)) {
            self.show_line(host, path, line);
        }
        if let Some(path) = self.keyboard_due.take_if(|path| self.files_with_page.contains(path)) {
            self.give_keyboard(host, &path);
        }
    }

    /// Gives the file at `path` the keyboard, its pane picked by a click
    /// on its tab, a key, or a press in the pane; a page made later takes
    /// it once made (`keyboard_due`).
    ///
    /// Needed so a key goes to the file in use (`FilePage::take_keyboard`).
    /// A file shown from the tree takes no keyboard: the tree keeps it,
    /// for its arrow keys.
    fn give_keyboard(&mut self, host: &mut Host<AppState>, path: &str) {
        // Its pane is a guest in another project's page, which gave it the
        // keyboard (`show_guest`).
        if self.shown_in(path).is_some() {
            return;
        }
        let kind: PaneKind = PaneKind::of(project_and_path(path, &self.folder).1);
        let has_page: bool = self.files_with_page.contains(path)
            && ProjectPage::box_of(host, path).is_some_and(|(_, content)| {
                match kind {
                    PaneKind::Terminal(_) => host.with_child_page(content, |terminal: &mut TerminalPage, host| terminal.take_keyboard(host)),
                    PaneKind::Live => host.with_child_page(content, |live: &mut LivePage, host| live.take_keyboard(host)),
                    PaneKind::Chat(_) => host.with_child_page(content, |chat: &mut ChatPage, host| chat.take_keyboard(host)),
                    PaneKind::File => host.with_child_page(content, |file: &mut FilePage, host| file.take_keyboard(host)),
                    PaneKind::Create => host.with_child_page(content, |create: &mut CreatePage, host| create.take_keyboard(host)),
                    PaneKind::Guest { .. } | PaneKind::Tree => false,
                }
            });
        self.keyboard_due = (!has_page).then(|| path.to_string());
    }

    /// Saves what was typed in this project's files, wherever their panes
    /// are, and in the guests here, and is not on the disk.
    ///
    /// Returns whether all of it is now. The page of a file that cannot be
    /// saved says why.
    pub fn save_files(&mut self, host: &mut Host<AppState>) -> bool {
        for path in self.unsaved(host.app) {
            self.save_file(host, &path);
        }
        self.unsaved(host.app).is_empty()
    }

    /// The files with changes that are not on the disk: this project's, then
    /// the guests here.
    fn unsaved(&self, app: &AppState) -> Vec<String> {
        let guests = self.guests.keys().filter(|path| self.is_guest_unsaved(app, path)).cloned();
        app.unsaved_in(&self.folder).map(str::to_string).chain(guests).collect()
    }

    fn is_guest_unsaved(&self, app: &AppState, path: &str) -> bool {
        let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
        app.unsaved_in(of).any(|unsaved| unsaved == own)
    }

    /// `save_files` for the file at `path`. True for one with no text.
    ///
    /// A file whose pane did not show yet has no page: what an earlier run kept
    /// of it is saved with none.
    fn save_file(&self, host: &mut Host<AppState>, path: &str) -> bool {
        let mut is_saved: Option<bool> = None;
        self.with_file_page(host, path, |file, host| is_saved = Some(file.save(host)));
        is_saved.unwrap_or_else(|| {
            let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
            let file: UnsavedFile = UnsavedFile { project: of.to_path_buf(), path: own.to_string() };
            !host.app.kept_typing.files().contains(&file) || host.app.kept_typing.save(&file)
        })
    }

    /// Picks the tab of a file that could not be saved: its page says why.
    pub fn show_unsaved(&mut self, host: &mut Host<AppState>) {
        if let Some(path) = self.unsaved(host.app).into_iter().find(|path| self.open_files.contains(path)) {
            host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::Str(path)));
        }
    }

    /// The folder of the project in whose page a file that keeps the project
    /// in `folder` from closing shows (`save_files`): its own, or the one the
    /// file is a guest in.
    pub(crate) fn project_with_unsaved(host: &mut Host<AppState>, folder: &Path) -> PathBuf {
        let mut shown_in: Option<PathBuf> = None;
        ProjectPage::with_project_page(host, folder, |page, host| shown_in = page.unsaved(host.app).iter().find_map(|path| page.shown_in(path)));
        shown_in.unwrap_or_else(|| folder.to_path_buf())
    }

    /// Whether a tab says something else of its file than is true now: that it
    /// is saved, or that it is not.
    fn are_dots_stale(&self, app: &AppState) -> bool {
        // Asked at each frame: nothing is allocated.
        let is_guest = |path: &&String| self.guests.contains_key(*path);
        !app.unsaved_in(&self.folder).eq(self.unsaved_shown.iter().filter(|path| !is_guest(path))) || self.guests.keys().any(|path| self.is_guest_unsaved(app, path) != self.unsaved_shown.contains(path))
    }

    /// Shows a dot on the tab of each file that is not saved. One that was
    /// only looked at stays from now on: the next file must not take its
    /// place.
    fn follow_unsaved(&mut self, host: &mut Host<AppState>) {
        if !self.are_dots_stale(host.app) {
            return;
        }
        self.unsaved_shown = self.unsaved(host.app);
        self.temporary_files.retain(|path| !self.unsaved_shown.contains(path));
        self.show_open_files(host);
    }

    /// The page of the open file at `path` shows its lines now, or does not any
    /// more (`shows`): "Wrap" comes over them, or goes.
    pub fn note_lines(&mut self, host: &mut Host<AppState>, path: String, shows: bool) {
        self.files_of_lines.retain(|of_lines| *of_lines != path);
        if shows {
            self.files_of_lines.push(path);
        }
        self.show_open_files(host);
    }

    /// Notes whether the `.gogo` file at `path`, which opens now, shows its
    /// page beside its text: as "Gogo UI preview" in Settings says, for a file
    /// the person opens or for one that Pick opens from Run live.
    fn decide_preview(&mut self, host: &Host<AppState>, path: &str) {
        self.files_without_preview.retain(|without| without != path);
        if is_gogo(project_and_path(path, &self.folder).1) && !host.app.settings.gogo_preview.shows(self.is_opening_for_live_pick) {
            self.files_without_preview.push(path.to_string());
        }
    }

    /// The page of the open `.gogo` file at `path` shows beside its text now,
    /// or does not any more (`shows`): "Preview" over it is lit so.
    pub fn note_preview(&mut self, host: &mut Host<AppState>, path: String, shows: bool) {
        self.files_without_preview.retain(|without| *without != path);
        if !shows {
            self.files_without_preview.push(path);
        }
        self.show_open_files(host);
    }

    /// Shows the page of the open `.gogo` file at `path` beside its text, or
    /// the text alone: "Preview" over it was pressed.
    fn set_preview(&mut self, host: &mut Host<AppState>, path: String, shows: bool) {
        if let Some((_, content)) = ProjectPage::box_of(host, &path).filter(|_| self.files_with_page.contains(&path)) {
            host.with_child_page(content, |file: &mut FilePage, host| file.show_preview(host, shows));
        }
        self.note_preview(host, path, shows);
    }

    /// Lights "Wrap" as the settings say now: Alt+Z in a file, or "Wrap" over
    /// one of another project, may have turned it.
    fn follow_wrap(&mut self, host: &mut Host<AppState>) {
        let wraps: bool = host.app.settings.wraps_lines;
        if std::mem::replace(&mut self.is_wrap_lit, wraps) != wraps {
            self.show_open_files(host);
        }
    }

    /// Whether the pane of the open file at `path` was put in use last.
    pub fn is_in_use(&self, path: &str) -> bool {
        self.file_in_use.as_deref() == Some(path)
    }

    /// `is_in_use` for the pane at `path` of the project in `of`, which may
    /// be a guest here.
    pub fn is_pane_in_use(&self, of: &Path, path: &str) -> bool {
        self.file_in_use.as_deref().is_some_and(|in_use| project_and_path(in_use, &self.folder) == (of, path))
    }

    /// The line the caret is in, when the file in use is a `.gogo` file of
    /// the project in `of`.
    ///
    /// Needed by the program that runs live, which may be a guest here: it
    /// knows its own project's files by their paths in that project.
    pub fn gogo_line_in_use_of(&self, host: &mut Host<AppState>, of: &Path) -> Option<Line> {
        let path: &String = self.file_in_use.as_ref()?;
        let (project, own): (&Path, &str) = project_and_path(path, &self.folder);
        if project != of || !is_gogo(own) {
            return None;
        }
        let (_, content) = ProjectPage::box_of(host, path)?;
        let mut line: Option<u32> = None;
        host.with_child_page(content, |_: &mut FilePage, host| line = FilePage::selected_line(host));
        line.map(|line| Line { file: own.into(), line })
    }

    /// The pane of the open file at `path`, and the box in it that the
    /// file's page shows in.
    fn box_of(host: &Host<AppState>, path: &str) -> Option<(NodeId, NodeId)> {
        host.ui.row_for_key(NAMES.panes, &ItemKey::from(path)).map(|pane| (pane, NAMES.open_files.at(pane).content))
    }

    /// Frees the page of the open file at `path`, before its pane goes.
    fn free_page(&mut self, host: &mut Host<AppState>, path: &str) {
        if self.files_with_page.remove(path)
            && let Some((_, content)) = ProjectPage::box_of(host, path)
        {
            host.nav.close_child_page(content, path);
        }
        self.files_of_lines.retain(|of_lines| of_lines != path);
        let session: &str = match PaneKind::of(path) {
            PaneKind::Terminal(id) => return self.leave_terminal(host, id),
            PaneKind::Live => return host.app.end_live_run(&self.folder),
            PaneKind::File | PaneKind::Tree | PaneKind::Create => return,
            // Its own project does what it does when its pane closes there.
            PaneKind::Guest { path: own, project } => {
                let (own, project): (String, PathBuf) = (own.to_string(), PathBuf::from(project));
                self.guests.remove(path);
                if !ProjectPage::with_project_page(host, &project, |page, host| page.guest_closed(host, &own)) {
                    // Its function runs: a press in its tree opened what
                    // takes this pane's place.
                    host.app.closed_guests.push((project, own));
                }
                return;
            }
            PaneKind::Chat(session) => session,
        };
        self.leave_chat(host, session);
    }

    /// The pane of the chat of the session in the folder `session` goes. A
    /// session that was only looked at, or in which nothing was said, goes
    /// with it.
    fn leave_chat(&mut self, host: &mut Host<AppState>, session: &str) {
        // Claude ends its turn in a chat nobody sees, and its program then
        // ends.
        let chat: Option<Arc<Chat>> = host.app.chats_of(&self.folder).find(|chat| chat.session == session).cloned();
        if let Some(chat) = &chat {
            chat.set_has_page(false);
        }
        let is_look: bool = self.end_look(session);
        if chat.as_ref().is_some_and(|chat| chat.has_remote_control()) {
            // The person goes on in it elsewhere.
            self.show_rows(host);
        } else if is_look {
            // Its conversation stays where it was held.
            self.drop_session(host, session);
            self.show_rows(host);
        } else if chat.is_some_and(|chat| !chat.has_begun()) {
            self.drop_unused(host, session);
            self.show_rows(host);
        }
    }

    /// Closes the pane of the open file at `path`. The tree shows the file
    /// whose tab is picked in its place.
    pub fn close_pane(&mut self, host: &mut Host<AppState>, path: &str) {
        self.free_page(host, path);
        self.open_files.retain(|open| open != path);
        self.temporary_files.retain(|path| self.open_files.contains(path));
        self.show_open_files(host);
        if let Some(Pane::File(ItemKey::Str(path))) = host.ui.picked_tab(NAMES.panes) {
            self.show_in_tree(host, &path);
        }
    }

    /// Gives away the panes `panes`, as the Dock names them, to the page of
    /// the project in `to`: each leaves this page, stays of the project it
    /// is of, and is a guest there (`give_guest`, `give_tree`).
    ///
    /// Needed when the person lets go of this project's panes over another
    /// project's panes (`take_panes_from_outside` there).
    ///
    /// Returns what that page needs to take each pane.
    pub(crate) fn give_panes(&mut self, host: &mut Host<AppState>, panes: &[OutsidePane], to: &Path) -> Vec<GivenPane> {
        let mut given: Vec<GivenPane> = Vec::new();
        for pane in panes {
            given.extend(match pane {
                OutsidePane::Row(ItemKey::Str(path)) if self.open_files.contains(path) => Some(self.give_guest(host, path, to)),
                OutsidePane::Written(node) if *node == NAMES.side_pane => Some(self.give_tree(host, to)),
                _ => None,
            });
        }
        if !given.is_empty() {
            self.temporary_files.retain(|path| self.open_files.contains(path));
            self.show_open_files(host);
            if let Some(Pane::File(ItemKey::Str(path))) = host.ui.picked_tab(NAMES.panes) {
                self.show_in_tree(host, &path);
            }
            self.keep(host);
        }
        given
    }

    /// `give_panes` for the pane "Project": the tree's page goes as it is,
    /// and the pane hides here until the tree is back (`take_tree_home`).
    ///
    /// Needed so the tree of one project lies beside another project's
    /// panes. This page still writes its rows and hears what the person
    /// does in it (`in_tree`, `take_tree_note`).
    fn give_tree(&mut self, host: &mut Host<AppState>, to: &Path) -> GivenPane {
        self.note_guest_shown_in(TREE_PATH, to);
        let page: Option<(ChildPageBoxId, String)> = Some((host.child_page_box_id(NAMES.tree), TREE_KEY.to_string()));
        // Back in the Dock, and hidden there: a window of its own closes.
        if let Some(window) = host.ui.runtime.pane_window_of(&host.ui.page, NAMES.side_pane) {
            host.ui.runtime.close_pane_window(&host.ui.page, window);
        }
        ProjectPage::set_tree_shown(host, false);
        GivenPane { path: guest_path(&self.folder, TREE_PATH), page, look: Some(self.look_of(host, TREE_PATH)), shows_preview: None, shows_lines: false, is_temporary: false }
    }

    /// `give_panes` for the pane at `path`, of this project or a guest here:
    /// its page goes as it is, with what was typed in it, its caret, its
    /// place, and the program that runs in it.
    ///
    /// Needed so a pane lies beside another project's, and still is of the
    /// project it was opened in: that one lists it, names its tab, and
    /// closes it with itself. The project a pane is of notes where the pane
    /// shows now (`shown_elsewhere`).
    ///
    /// Returns a guest for the page in `to`, or that page's own pane, which
    /// comes home.
    fn give_guest(&mut self, host: &mut Host<AppState>, path: &String, to: &Path) -> GivenPane {
        let (of, own): (PathBuf, String) = {
            let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
            (of.to_path_buf(), own.to_string())
        };
        let look: PaneLook = self.guests.remove(path).unwrap_or_else(|| self.look_of(host, &own));
        if of == self.folder {
            self.note_guest_shown_in(&own, to);
        } else if of != to {
            ProjectPage::with_project_page(host, &of, |page, _| page.note_guest_shown_in(&own, to));
        }
        let content: Option<NodeId> = ProjectPage::box_of(host, path).map(|(_, content)| content).filter(|_| self.files_with_page.remove(path));
        let given = GivenPane {
            page: content.map(|content| (host.child_page_box_id(content), path.clone())),
            shows_preview: Some(!self.files_without_preview.contains(path)),
            shows_lines: self.files_of_lines.contains(path),
            is_temporary: self.temporary_files.contains(path),
            look: (of != to).then_some(look),
            path: if of == to { own } else { guest_path(&of, &own) },
        };
        self.open_files.retain(|open| open != path);
        self.files_of_lines.retain(|of_lines| of_lines != path);
        self.unsaved_shown.retain(|shown| shown != path);
        given
    }

    /// Hands out this project's pane at `path` for the page of the project
    /// in `to`, where something the person pressed opens it: the pane that
    /// is open here with its page, else a new one.
    ///
    /// Returns `None`, with the pane shown, when it is a guest in a third
    /// project's page.
    fn hand_out(&mut self, host: &mut Host<AppState>, path: &str, to: &Path) -> Option<GivenPane> {
        if let Some(shown_in) = self.shown_in(path).filter(|shown_in| shown_in != to) {
            self.show_guest(host, path, &shown_in);
            return None;
        }
        self.note_opened(path);
        if self.open_files.iter().any(|open| open == path) {
            return self.give_panes(host, &[OutsidePane::Row(ItemKey::from(path))], to).pop();
        }
        self.note_guest_shown_in(path, to);
        Some(GivenPane { path: guest_path(&self.folder, path), page: None, look: Some(self.look_of(host, path)), shows_preview: None, shows_lines: false, is_temporary: true })
    }

    /// Asks the project the pane at `path` is of for that pane, which is to
    /// open here (`hand_out`).
    ///
    /// Returns `None` when it does not: it shows elsewhere, or its project
    /// is closed.
    fn ask_for_pane(&self, host: &mut Host<AppState>, path: &str) -> Option<GivenPane> {
        let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
        let mut given: Option<GivenPane> = None;
        ProjectPage::with_project_page(host, of, |page, host| given = page.hand_out(host, own, &self.folder));
        given
    }

    /// Takes the panes of another project's page that the person let go
    /// over this page's panes, where the mark showed (`take_given`), or a row
    /// of a project's tree (`take_row_from_outside`).
    fn take_panes_from_outside(&mut self, host: &mut Host<AppState>) {
        let mut given: Vec<GivenPane> = Vec::new();
        if host.with_page_of_outside_panes(|from: &mut ProjectPage, host, panes| given = from.give_panes(host, panes, &self.folder)) {
            self.take_given(host, &given);
        } else {
            self.take_row_from_outside(host);
        }
    }

    /// Notes of `given`, a pane another project's page gave away, what this
    /// page keeps of each pane, before its tab shows.
    fn note_given(&mut self, given: &GivenPane) {
        let path: &String = &given.path;
        match &given.look {
            Some(look) => _ = self.guests.insert(path.clone(), look.clone()),
            None => self.shown_elsewhere.retain(|(shown, _)| shown != path),
        }
        if let Some(shows_preview) = given.shows_preview {
            self.files_without_preview.retain(|without| without != path);
            if !shows_preview {
                self.files_without_preview.push(path.clone());
            }
        }
        self.files_of_lines.retain(|of_lines| of_lines != path);
        if given.shows_lines {
            self.files_of_lines.push(path.clone());
        }
        self.temporary_files.retain(|temporary| temporary != path);
        if given.is_temporary {
            self.temporary_files.push(path.clone());
        }
        if given.page.is_some() {
            self.files_moved.insert(path.clone());
        }
    }

    /// Moves the page of `given` into the box `content` of its pane here.
    fn move_page_here(host: &mut Host<AppState>, given: &GivenPane, content: NodeId, as_key: &str) {
        if let Some((from, key)) = &given.page {
            host.nav.move_child_page_here_as(content, *from, key.as_str(), as_key);
        }
    }

    /// Takes `given`, panes another project's page gave away, where the
    /// Dock showed its mark, each with its page as it was: guests here, and
    /// this project's own that come home.
    fn take_given(&mut self, host: &mut Host<AppState>, given: &[GivenPane]) {
        let Some(last) = given.last().map(|pane| pane.path.clone()) else { return };
        for pane in given {
            // The person put it here: no other takes its place.
            self.note_given(&GivenPane { path: pane.path.clone(), page: pane.page.clone(), look: pane.look.clone(), is_temporary: false, ..*pane });
            // The tree's pane is no open file: its page writes it by itself.
            if pane.path != TREE_PATH && !self.open_files.contains(&pane.path) {
                self.open_files.push(pane.path.clone());
            }
        }
        self.show_open_files(host);
        let mut panes: Vec<NodeId> = Vec::new();
        for pane in given {
            let (node, content): (NodeId, NodeId) = if pane.path == TREE_PATH {
                // The tree is back in its own pane, which shows again.
                ProjectPage::set_tree_shown(host, true);
                (NAMES.side_pane, turbodot::gogo::NodeName::node(NAMES.tree))
            } else {
                let Some(found) = ProjectPage::box_of(host, &pane.path) else { continue };
                found
            };
            panes.push(node);
            ProjectPage::move_page_here(host, pane, content, if pane.path == TREE_PATH { TREE_KEY } else { pane.path.as_str() });
            // Its box shows the page that came: no frame of this page asks
            // for it, as `show_file_pages` does for an open file.
            if pane.path == TREE_PATH {
                let (home, start): (ChildPageBoxId, TreeStart) = self.tree_start(host);
                host.nav.show_child_page(NAMES.tree, TREE_KEY, move || ProjectTreePage::new(home, start));
            }
        }
        host.ui.land_panes_from_outside(&panes);
        if last != TREE_PATH {
            host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::Str(last.clone())));
            self.use_file(host, last);
        }
        // After the moves: the box shows the page that came, and makes none.
        self.show_file_pages(host, false);
        self.keep(host);
    }

    /// Opens the row that is alone in the one with the key `key`, which was
    /// opened, when it holds others and is closed; then the one alone in that,
    /// and so on.
    ///
    /// Needed because such a row is one more press on the way to the first
    /// file (docs/todo-claude.md/CL39).
    fn open_rows_alone(&mut self, host: &mut Host<AppState>, key: &RowKey) {
        let mut key: RowKey = key.clone();
        while let Some(alone) = row_alone_in(&self.side_rows, &key).filter(|alone| !ProjectPage::is_open(host, alone)).cloned() {
            ProjectPage::open_row(host, &alone);
            // What a folder holds comes from the disk.
            if let RowKey::File(_) = alone {
                self.read_rows(host);
            }
            key = alone;
        }
    }

    /// Whether there is a file at `path` to show, of this project or of a
    /// guest's: one on the disk, or one that Storvald carries itself.
    fn can_open(&self, path: &str) -> bool {
        let (of, own): (&Path, &str) = project_and_path(path, &self.folder);
        is_carried(own) || of.join(own).is_file()
    }

    /// Takes out of `temporary_files` the file whose place the next one that
    /// opens takes: the one in the group of tabs where that one opens. Each
    /// group has one of its own, as in VS Code: a file opened in one group
    /// closes none in another.
    ///
    /// Gotcha: a tab the person dragged into a group that has such a file
    /// makes two. The one opened last gives its place, and the other is kept
    /// from now on: they put it there.
    ///
    /// Returns where that file is in `open_files`; `None` when the group has
    /// none.
    fn take_temporary(&mut self, host: &Host<AppState>) -> Option<usize> {
        let (beside, others): (Vec<String>, Vec<String>) = self.temporary_files.drain(..).partition(|path| ProjectPage::box_of(host, path).is_some_and(|(pane, _)| host.ui.is_new_pane_beside(pane)));
        self.temporary_files = others;
        let before: String = beside.into_iter().next_back()?;
        self.open_files.iter().position(|open| *open == before)
    }

    /// Opens the file at `path` in a pane, or picks the pane it has. A new
    /// one is temporary: it takes the place of the temporary one in its group
    /// of tabs, and the next file there takes its place, unless it is kept
    /// (`keep_file`).
    ///
    /// What was typed in the others is saved: the Ctrl+P box took the keyboard
    /// out of a text with no word to its page (`Host::focus`).
    fn open_file(&mut self, host: &mut Host<AppState>, path: String) {
        // A row the person let go of: its pane opens where they did
        // (`take_row_from_outside`).
        if self.row_let_go != dragged_rows::RowLetGo::None {
            self.row_let_go = dragged_rows::RowLetGo::Opens(path);
            return;
        }
        // A press in the tree, which is a guest in another project's page:
        // what it opens shows there, beside the tree.
        if self.is_opening_from_tree
            && let Some(tree_in) = self.shown_in(TREE_PATH)
        {
            return self.open_where_tree_is(host, path, &tree_in);
        }
        // Its pane is a guest in another project's page: it shows there.
        if let Some(shown_in) = self.shown_in(&path) {
            return self.show_guest(host, &path, &shown_in);
        }
        // Another project's: that one says what its tab does, and its pane
        // may be open there.
        if !self.open_files.contains(&path)
            && let PaneKind::Guest { .. } = PaneKind::of(&path)
        {
            if let Some(given) = self.ask_for_pane(host, &path) {
                self.open_where_person_is(host, path, Some(&given));
            }
            return;
        }
        self.open_where_person_is(host, path, None);
    }

    /// `open_here`: from a tree, among the files in its window
    /// (`open_from_tree`); from any other pane, in that one's group of tabs.
    fn open_where_person_is(&mut self, host: &mut Host<AppState>, path: String, given: Option<&GivenPane>) {
        match self.tree_in_use(host) {
            Some(tree) => self.open_from_tree(host, tree, path, given),
            None => self.open_here(host, path, given),
        }
    }

    /// The pane of the tree the person is in: this project's own, or that of
    /// another project, a guest here. `None`: they are in another pane, or
    /// asked for a new tab beside the tree's own (`open_new_tab`).
    fn tree_in_use(&self, host: &Host<AppState>) -> Option<NodeId> {
        if self.is_opening_in_group_in_use {
            return None;
        }
        match ProjectPage::pane_in_use(host).filter(|_| !self.is_opening_from_tree) {
            None => Some(NAMES.side_pane),
            Some(path) if is_tree(&path) => ProjectPage::box_of(host, &path).map(|(pane, _)| pane),
            Some(_) => None,
        }
    }

    /// `open_file` for a pane that is to be in this page. `given`: another
    /// project handed it out for this page (`hand_out`).
    fn open_here(&mut self, host: &mut Host<AppState>, path: String, given: Option<&GivenPane>) {
        self.save_files(host);
        // Before the pane of the one in use can go.
        self.use_file(host, path.clone());
        // A guest's own project notes it as it hands the pane out.
        self.note_opened(&path);
        if !self.open_files.contains(&path) {
            match self.take_temporary(host) {
                Some(at) => {
                    let before: String = std::mem::replace(&mut self.open_files[at], path.clone());
                    self.free_page(host, &before);
                }
                None => self.open_files.push(path.clone()),
            }
            self.temporary_files.push(path.clone());
            self.decide_preview(host, &path);
            if let Some(given) = given {
                self.note_given(given);
            }
            self.show_open_files(host);
            if let Some((given, (_, content))) = given.zip(ProjectPage::box_of(host, &path)) {
                ProjectPage::move_page_here(host, given, content, &path);
            }
        }
        host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::Str(path.clone())));
        ProjectPage::bring_window_to_front(host, &path);
    }

    /// `open_here` for what the person opens from a tree, the one in the pane
    /// `tree` here: in the window that pane is in, in the group of tabs used
    /// last that shows no tree, or in a new group beside the tree when that
    /// window has no files.
    ///
    /// Needed so a file opens in one place whichever tree it is pressed in,
    /// this project's own or a guest, and the tree stays in view.
    ///
    /// Gotcha: a tree is covered when the only files there are tabs behind it.
    fn open_from_tree(&mut self, host: &mut Host<AppState>, tree: NodeId, path: String, given: Option<&GivenPane>) {
        let is_beside = |key: &ItemKey| matches!(key, ItemKey::Str(path) if !is_tree(path));
        if self.open_files.contains(&path) || host.ui.open_new_panes_in_window_of(tree, is_beside) {
            return self.open_here(host, path, given);
        }
        // In a group of its own: it takes no other one's place.
        let temporary: Vec<String> = std::mem::take(&mut self.temporary_files);
        self.open_here(host, path.clone(), given);
        self.temporary_files.splice(0..0, temporary);
        self.show_open_files(host);
        ProjectPage::move_pane_beside(host, &path, tree);
    }

    /// Opens `path` in the page of the project in `to`, where this project's
    /// tree is a guest, as a guest there (`open_from_tree`).
    ///
    /// Needed because the person who presses a row there looks at that
    /// page: a pane opened here would show behind another project's tab.
    fn open_where_tree_is(&mut self, host: &mut Host<AppState>, path: String, to: &Path) {
        let tree: String = guest_path(&self.folder, TREE_PATH);
        let Some(given) = self.hand_out(host, &path, to) else { return };
        ProjectPage::with_project_page(host, to, |page, host| {
            let Some((tree, _)) = ProjectPage::box_of(host, &tree) else { return };
            page.open_from_tree(host, tree, given.path.clone(), Some(&given));
            // A file takes no keyboard: the tree keeps it, for its arrow keys.
            if PaneKind::of(&path) != PaneKind::File {
                page.give_keyboard(host, &given.path);
            }
        });
    }

    /// Brings the window to the front in which the pane of the open file at
    /// `path` shows, when it is in one of its own.
    ///
    /// Needed because that window may lie behind others: a press on the
    /// file's row then showed nothing.
    fn bring_window_to_front(host: &mut Host<AppState>, path: &str) {
        if let Some((pane, _)) = ProjectPage::box_of(host, path) {
            host.nav.bring_pane_window_to_front(pane);
        }
    }

    /// Opens the file at `path`, when the project has it, with `line` of its
    /// text selected and in view: a line, or a name on it.
    ///
    /// Needed for a box picked in a `.gogo` file's page that a widget of
    /// another file brings: its line is in that file.
    pub fn open_at(&mut self, host: &mut Host<AppState>, path: String, line: impl Into<PlaceToShow>) {
        let line: PlaceToShow = line.into();
        if !self.can_open(&path) {
            return;
        }
        self.open_file(host, path.clone());
        self.show_line(host, path, line);
        self.show_file_pages(host, false);
    }

    /// Shows `line` in the open file at `path`, wherever its pane is: now, or
    /// as its page is made.
    fn show_line(&mut self, host: &mut Host<AppState>, path: String, line: PlaceToShow) {
        if self.open_files.contains(&path) {
            let mut line: Option<PlaceToShow> = Some(line);
            if let Some((_, content)) = ProjectPage::box_of(host, &path).filter(|_| self.files_with_page.contains(&path)) {
                host.with_child_page(content, |file: &mut FilePage, host| {
                    if let Some(line) = line.take() {
                        file.show_at(host, line);
                    }
                });
            }
            if let Some(line) = line {
                self.line_due = Some((path, line));
            }
            return;
        }
        // Its pane is in another project's page: the project it is of knows
        // which.
        if let Some(shown_in) = self.shown_in(&path) {
            let guest: String = guest_path(&self.folder, &path);
            ProjectPage::with_project_page(host, &shown_in, |page, host| page.show_line(host, guest, line));
        } else if let PaneKind::Guest { path: own, project } = PaneKind::of(&path) {
            ProjectPage::with_project_page(host, Path::new(project), |page, host| page.show_line(host, own.to_string(), line));
        }
    }

    /// Opens the file at `path`, at `line` when there is one, picks its row and
    /// gives it the keyboard: where a name in another file leads.
    pub fn go_to(&mut self, host: &mut Host<AppState>, path: String, line: Option<PlaceToShow>) {
        if self.open_files.contains(&path) || self.can_open(&path) {
            self.go_to_pane(host, path, line);
        }
    }

    /// `go_to` for a pane that is known to be there to open.
    fn go_to_pane(&mut self, host: &mut Host<AppState>, path: String, line: Option<PlaceToShow>) {
        let has_page: bool = self.files_with_page.contains(&path);
        // A page made now takes it as it is made.
        self.keyboard_due = (!has_page).then(|| path.clone());
        match line {
            Some(line) => self.open_at(host, path.clone(), line),
            None => self.open_file(host, path.clone()),
        }
        if !self.open_files.contains(&path) {
            // It shows in another project's page, which gave it the keyboard.
            self.keyboard_due = None;
            return;
        }
        self.show_in_tree(host, &path);
        if has_page {
            self.give_keyboard(host, &path);
        }
    }

    /// As `go_to`, with the pane at `beside`, where the person is, still in view:
    /// the file opens in another group of tabs, or in a new one when there is
    /// none.
    pub fn go_beside(&mut self, host: &mut Host<AppState>, beside: &str, path: String, line: Option<PlaceToShow>) {
        if self.open_files.contains(&path) || self.can_open(&path) {
            self.go_to_pane_beside(host, beside, path, line);
        }
    }

    /// `go_beside` for a pane that is known to be there to open.
    fn go_to_pane_beside(&mut self, host: &mut Host<AppState>, beside: &str, path: String, line: Option<PlaceToShow>) {
        let is_open: bool = self.open_files.contains(&path);
        // The group used last is that of `beside`.
        let is_behind: bool = ProjectPage::box_of(host, &path).is_some_and(|(pane, _)| host.ui.is_new_pane_beside(pane));
        let other: Option<String> = self.shown_beside(host, beside).filter(|_| !is_open);
        let must_move: bool = other.is_none() && (!is_open || is_behind);
        if let Some(other) = other {
            // Now that one is, and a new pane opens in it.
            host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::Str(other)));
        }
        self.go_to_pane(host, path.clone(), line);
        if must_move {
            self.move_beside(host, &path, beside);
        }
    }

    /// Runs the commands of the block `code` in a terminal beside the pane at
    /// `pane`, a chat of the project in `of` (`AppState::run_code`), and gives
    /// it the keyboard: a command may ask something.
    pub fn run_code_beside_pane_of(&mut self, host: &mut Host<AppState>, of: &Path, pane: &str, code: &CodeBlock) {
        let Some(terminal) = host.app.run_code(of, code) else { return };
        let path: String = self.path_here(of, &terminal_path(terminal));
        self.go_to_pane_beside(host, &self.path_here(of, pane), path.clone(), None);
        self.keep_file(host, &path);
    }

    /// The pane that shows in another group of tabs than the one at
    /// `beside`: a file's before a chat's or a terminal's. `None` with one
    /// group alone.
    fn shown_beside(&self, host: &Host<AppState>, beside: &str) -> Option<String> {
        // Each group shows one pane.
        let shows = |open: &&String| *open != beside && ProjectPage::box_of(host, open).is_some_and(|(pane, _)| host.ui.is_pane_shown(pane));
        self.open_files.iter().filter(shows).max_by_key(|open| PaneKind::of(project_and_path(open, &self.folder).1) == PaneKind::File).cloned()
    }

    /// `go_beside` the program that runs live, for the line of a box that Pick
    /// picked in it.
    ///
    /// Needed apart from `go_beside` because a `.gogo` file that opens for a
    /// pick shows its text alone unless Settings say otherwise
    /// (`GogoPreview`): the program beside it is the page already.
    ///
    /// `of`: the project the program is of (`go_beside_pane_of`).
    pub fn go_beside_live_pick(&mut self, host: &mut Host<AppState>, of: &Path, path: String, line: Option<PlaceToShow>) {
        self.is_opening_for_live_pick = true;
        self.go_beside_pane_of(host, of, LIVE_PATH, &path, line);
        self.is_opening_for_live_pick = false;
    }

    /// `open_link` for the file at `path` of the project in `of`.
    ///
    /// Needed by a page whose pane may be a guest here, in another project's
    /// page: its links lead to its own project's files, which open here,
    /// where the person pressed.
    pub fn open_link_of(&mut self, host: &mut Host<AppState>, of: &Path, path: &str) {
        self.open_link(host, self.path_here(of, path));
    }

    /// `open_at` for the file at `path` of the project in `of`
    /// (`open_link_of`).
    pub fn open_at_of(&mut self, host: &mut Host<AppState>, of: &Path, path: &str, line: impl Into<PlaceToShow>) {
        self.open_at(host, self.path_here(of, path), line);
    }

    /// `go_beside` for the pane at `pane` of the project in `of`, whose page
    /// asks for the file at `path` of that project (`open_link_of`).
    pub fn go_beside_pane_of(&mut self, host: &mut Host<AppState>, of: &Path, pane: &str, path: &str, line: Option<PlaceToShow>) {
        let beside: String = self.path_here(of, pane);
        self.go_beside(host, &beside, self.path_here(of, path), line);
    }

    /// Opens the file at `path` of the project in `of` that Storvald wrote
    /// just now, picks its row and gives it the keyboard.
    ///
    /// Needed apart from `go_to` so the side pane has the row at once: the
    /// OS tells of a new file a moment later.
    pub fn open_new_file(&mut self, host: &mut Host<AppState>, of: &Path, path: &str) {
        self.tell_project(host, of, &[of.join(path)]);
        self.go_to(host, self.path_here(of, path), None);
    }

    /// Tells the page of the project in `of`, this one or that of a guest
    /// here, that the files `changed` are other ones now.
    fn tell_project(&mut self, host: &mut Host<AppState>, of: &Path, changed: &[PathBuf]) {
        if of == self.folder {
            self.files_changed(host, changed);
        } else {
            ProjectPage::with_project_page(host, of, |page, host| page.files_changed(host, changed));
        }
    }

    /// Opens the file at `path`, when the project has it, and picks its row in
    /// the tree.
    pub(crate) fn open_in_tree(&mut self, host: &mut Host<AppState>, path: String) {
        if self.can_open(&path) {
            self.open_file(host, path.clone());
            self.show_in_tree(host, &path);
        }
    }

    /// Opens the file at `path` that a link in an open one leads to, when
    /// the project has it.
    pub fn open_link(&mut self, host: &mut Host<AppState>, path: String) {
        if self.can_open(&path) {
            self.open_file(host, path);
        }
    }

    /// Opens the person's own file at `path`, in their `.claude` folder, for
    /// a page of the project in `of`, and picks its row. It may have been
    /// made just now. `is_typed_in`: ready to type in.
    ///
    /// Needed apart from `open_link` so the side pane has the row at once: the
    /// OS tells of a new file a moment later, and never in a folder that was not
    /// there when this page began to listen.
    pub fn open_own_file(&mut self, host: &mut Host<AppState>, of: &Path, path: &str, is_typed_in: bool) {
        for folder in self.ai_folders.system_parts().into_iter().filter(|folder| folder.is_dir()) {
            host.files.watch(folder);
        }
        self.tell_project(host, of, &[PathBuf::from(path)]);
        let path: String = self.path_here(of, path);
        self.open_file(host, path.clone());
        self.show_in_tree(host, &path);
        if is_typed_in {
            match ProjectPage::box_of(host, &path).filter(|_| self.files_with_page.contains(&path)) {
                Some((_, content)) => {
                    host.with_child_page(content, |file: &mut FilePage, host| file.start_typing(host));
                }
                None => self.typing_due = Some(path),
            }
        }
    }

    /// Selects the file at `path` in the side pane and scrolls just enough to
    /// show its row, opening what it lies in first: `docs/cards/a.md` opens
    /// `docs` and `docs/cards`.
    ///
    /// Needed so the side pane shows where the file in view lies, as VS
    /// Code's list of files follows its picked tab.
    ///
    /// A file can be in two lists. The row that is picked stays when it is
    /// this file's; else it is picked in Files, then in Todos, then in
    /// "Skills & rules", the first of them that is open and has it. A list
    /// the person closed stays closed: with none, no row is picked.
    ///
    /// Gotcha: for a file in a session's folder, such as the rest of a long text
    /// in its chat, the session's row is picked. In Files it would open four
    /// folders that the person never looks into.
    fn show_in_tree(&mut self, host: &mut Host<AppState>, path: &str) {
        self.use_file(host, path.to_string());
        // A guest's row is in the tree of its own project, which may be in
        // view too.
        if let PaneKind::Guest { path: own, project } = PaneKind::of(path) {
            ProjectPage::pick_no_row(host);
            ProjectPage::with_project_page(host, Path::new(project), |page, host| page.pick_in_tree(host, own));
            return;
        }
        self.pick_in_tree(host, path);
    }

    /// `show_in_tree` for a pane of this project, with nothing put in use:
    /// the pane may be a guest in another project's page.
    fn pick_in_tree(&mut self, host: &mut Host<AppState>, path: &str) {
        if PaneKind::of(path) == PaneKind::Live && ProjectPage::is_open(host, &RowKey::List(List::WorkingOn)) && self.has_row(&RowKey::LiveRun) {
            self.pick_row(host, &RowKey::LiveRun);
            return;
        }
        if path == CREATE_PATH && ProjectPage::is_open(host, &RowKey::List(List::WorkingOn)) {
            self.pick_row(host, &RowKey::Create);
            return;
        }
        let terminal: Option<&Arc<Terminal>> = terminal_of_path(path).and_then(|id| self.terminals.iter().find(|terminal| terminal.id == id));
        if let Some(session) = session_of_chat(path).or_else(|| terminal?.session.as_deref()) {
            self.show_session_in_tree(host, session);
            return;
        }
        if let Some(terminal) = terminal.filter(|_| ProjectPage::is_open(host, &RowKey::List(List::WorkingOn))) {
            let key: RowKey = self.row_of_typed_claude(terminal.id).unwrap_or(RowKey::Terminal(terminal.id));
            self.pick_row(host, &key);
            return;
        }
        let picked: Vec<ItemKey> = ProjectPage::in_tree(host, |_, host| host.ui.selected_keys(TREE.lists)).unwrap_or_default();
        let mut keys: Vec<RowKey> = picked.iter().filter_map(RowKey::of).filter(|key| key.path() == Some(path)).collect();
        if let Some(session) = session_of_file(path).filter(|_| keys.is_empty()) {
            self.show_session_in_tree(host, session);
            return;
        }
        keys.extend([RowKey::File(path.to_string()), RowKey::Todo(path.to_string()), RowKey::Elsewhere(path.to_string()), RowKey::AiFile(path.to_string())]);
        let shown: Option<RowKey> = keys.into_iter().find(|key| match key {
            // Its row may not be there yet: it lies in a closed folder.
            RowKey::File(_) => ProjectPage::is_open(host, &RowKey::List(List::Files)) && !Path::new(path).is_absolute() && !is_carried(path),
            RowKey::Todo(_) => ProjectPage::is_open(host, &RowKey::List(List::Todos)) && self.has_row(key),
            RowKey::Elsewhere(_) => ProjectPage::is_open(host, &RowKey::List(List::Files)) && self.has_row(key),
            _ => ProjectPage::is_open(host, &RowKey::List(List::SkillsAndRules)) && self.has_row(key),
        });
        let Some(key) = shown else {
            ProjectPage::pick_no_row(host);
            return;
        };
        if let RowKey::File(_) = key {
            let mut is_folder_opened: bool = false;
            for (end, _) in path.match_indices('/') {
                is_folder_opened |= ProjectPage::open_row(host, &RowKey::File(path[..end].to_string()));
            }
            // Their rows come from the disk, as at a tap on a folder.
            if is_folder_opened {
                self.read_rows(host);
            }
        } else {
            self.open_rows_over(host, &key);
        }
        self.pick_row(host, &key);
    }

    /// Picks the row of the session in the folder `session`, when "Working on"
    /// is open and shows it: one under "Earlier" stays folded away.
    fn show_session_in_tree(&self, host: &mut Host<AppState>, session: &str) {
        let shown: Option<RowKey> = self.row_of_session(session).filter(|key| ProjectPage::is_open(host, &RowKey::List(List::WorkingOn)) && (matches!(key, RowKey::Session(_)) || ProjectPage::is_open(host, &RowKey::earlier())));
        match shown {
            Some(key) => self.pick_row(host, &key),
            None => ProjectPage::pick_no_row(host),
        }
    }

    /// The row of the session in the folder `session`: among what runs, else
    /// under "Earlier", where a look at a conversation held elsewhere has the
    /// conversation's own. `None` before its row is there.
    fn row_of_session(&self, session: &str) -> Option<RowKey> {
        let conversation: Option<&str> = self.sessions.iter().find(|kept| kept.folder == session).and_then(|kept| kept.conversation());
        let of_conversation = |key: fn(String) -> RowKey| conversation.map(|id| key(id.to_string()));
        let keys: [Option<RowKey>; 3] = [of_conversation(RowKey::Session), Some(RowKey::EarlierSession(session.to_string())), of_conversation(RowKey::Conversation)];
        keys.into_iter().flatten().find(|key| self.has_row(key))
    }

    /// Whether the side pane has a row with the key `key`, in a closed list
    /// or in an open one.
    fn has_row(&self, key: &RowKey) -> bool {
        self.side_rows.iter().any(|row| row.key == *key)
    }

    /// Picks the row with the key `key` and scrolls just enough to show it.
    fn pick_row(&self, host: &mut Host<AppState>, key: &RowKey) {
        let key: ItemKey = ItemKey::from(key);
        ProjectPage::in_tree(host, |_, host| {
            // An error: more than one key, which this is not.
            let _ = host.ui.set_selected(TREE.lists, std::slice::from_ref(&key));
            host.ui.scroll_to_key(TREE.lists, &key);
        });
    }

    /// Opens every row the one with the key `key` lies in.
    fn open_rows_over(&self, host: &mut Host<AppState>, key: &RowKey) {
        let Some(at) = self.side_rows.iter().position(|row| row.key == *key) else { return };
        let mut level: u16 = self.side_rows[at].level;
        for row in self.side_rows[..at].iter().rev() {
            if row.level < level {
                level = row.level;
                ProjectPage::open_row(host, &row.key);
            }
        }
    }

    /// Opens what the project's private files lie in and picks the first: a
    /// press on the sentence that says there are some.
    fn show_private_files(&self, host: &mut Host<AppState>) {
        for path in &self.ai_files.private {
            self.open_rows_over(host, &RowKey::AiFile(path.clone()));
        }
        let folder: RowKey = private_memory_group();
        let first: Option<RowKey> = if self.has_row(&folder) { Some(folder) } else { self.ai_files.private.first().map(|path| RowKey::AiFile(path.clone())) };
        if let Some(key) = first {
            self.pick_row(host, &key);
        }
    }

    /// The path of what a press on the row `key` opens in a tab of its own: a
    /// file, or the chat of a session; `None` for a row that opens no tab, and
    /// for a session in a terminal, whose tab is kept from the start.
    fn path_of_row(&self, key: &RowKey) -> Option<String> {
        let session: &Session = match key {
            RowKey::Session(id) | RowKey::Conversation(id) => self.sessions.iter().find(|session| session.conversations.contains(id))?,
            RowKey::EarlierSession(folder) => self.sessions.iter().find(|session| session.folder == *folder)?,
            key => return key.path().map(str::to_string),
        };
        Some(chat_path(&session.folder))
    }

    /// Keeps the pane at `path`, of this project or a guest here: no other
    /// takes its place. A chat's page asks for it once something is typed
    /// there.
    pub fn keep_file(&mut self, host: &mut Host<AppState>, path: &str) {
        if let PaneKind::Guest { path: own, project } = PaneKind::of(path) {
            ProjectPage::with_project_page(host, Path::new(project), |page, host| page.keep_session(host, own));
            return self.keep_tab(host, path);
        }
        self.keep_session(host, path);
        match self.shown_in(path) {
            Some(shown_in) => {
                let guest: String = guest_path(&self.folder, path);
                ProjectPage::with_project_page(host, &shown_in, |page, host| page.keep_tab(host, &guest));
            }
            None => self.keep_tab(host, path),
        }
    }

    /// The session of the chat at `path` that was made for a look is one of
    /// the project from now on, with a row that says so. Nothing for any
    /// other pane.
    fn keep_session(&mut self, host: &mut Host<AppState>, path: &str) {
        if let Some(session) = session_of_chat(path)
            && self.end_look(session)
        {
            self.show_rows(host);
            if self.file_in_use.as_deref() == Some(path) {
                self.show_session_in_tree(host, session);
            }
        }
    }

    /// The tab of the pane at `path` here is no temporary one any more.
    fn keep_tab(&mut self, host: &mut Host<AppState>, path: &str) {
        if self.temporary_files.iter().any(|temporary| temporary == path) {
            self.temporary_files.retain(|temporary| temporary != path);
            self.show_open_files(host);
        }
    }

    /// Takes the session in the folder `session` out of those made for a look
    /// (`made_for_a_look`). Returns whether it was one.
    fn end_look(&mut self, session: &str) -> bool {
        let at: Option<usize> = self.made_for_a_look.iter().position(|look| look == session);
        at.is_some_and(|at| {
            self.made_for_a_look.swap_remove(at);
            true
        })
    }

    /// Tells the pages of the open files that `key`, a file or a folder, has
    /// changed on the disk ("": anything may have). Each page is told, not
    /// only that of the file: a `.gogo` file's page is compiled again when
    /// a file it `uses` changed.
    ///
    /// The files of this project, wherever their panes are: a guest here
    /// hears it from its own project.
    fn tell_open_files(&self, host: &mut Host<AppState>, key: &str) {
        let here = self.files_with_page.iter().filter(|path| !self.guests.contains_key(*path));
        for path in here.chain(self.shown_elsewhere.iter().map(|(path, _)| path)) {
            self.with_file_page(host, path, |file, host| file.file_changed(host, key));
        }
    }

    /// Takes what a read brought: its rows, if the tree still shows the
    /// folders it read and nothing newer was read here, and its counts but
    /// those of files that were saved since it started. A file it did not
    /// come to is counted by the look through the project that follows.
    fn take(&mut self, host: &mut Host<AppState>, read: Read, reading: &Reading, reads_of_rows: u32) {
        self.files_note = if read.is_there { EMPTY_NOTE } else { GONE_NOTE };
        self.ai_files = read.ai_files;
        // Later ones are made here, or told of in `files_changed`.
        if self.left.is_some() {
            self.sessions = read.sessions;
        }
        if reads_of_rows == self.reads_of_rows && ProjectPage::open_folders(host) == reading.open {
            self.rows = read.rows;
        }
        let saved_since: HashSet<String> = std::mem::take(&mut self.saved_since);
        for (path, progress) in read.counted.into_iter().filter(|(path, _)| !saved_since.contains(path)) {
            self.note_count(path, progress);
        }
        let counted: &HashMap<String, Option<Progress>> = &self.counted;
        self.to_count.retain(|path| !counted.contains_key(path) || saved_since.contains(path));
        self.show_run(host, read.run_command);
        self.set_live_programs(host, read.live_programs);
        self.live_line = self.live_line_now(host);
        if let Some(todo_files) = read.todo_files {
            self.todo_files = Some(todo_files);
            self.note_changed_for_find(true);
            self.sum_folders();
            self.is_asked_for_files = false;
        }
        let mut gone_files: Vec<String> = read.gone_files;
        if self.live_programs.all.is_empty() && host.app.live_run(&self.folder).is_some_and(|run| run.borrow().is_asleep()) {
            gone_files.push(LIVE_PATH.to_string());
        }
        self.close_gone(host, &gone_files);
        self.show_rows(host);
        if let Some(left) = self.left.take() {
            self.show_as_left(host, &left);
        }
    }

    /// Closes the files `gone`, open when Storvald was closed and deleted
    /// since. One with typing that was not saved stays: that is all there is of
    /// it.
    ///
    /// Needed here, and not where the open files come back (`loaded`): the disk
    /// is asked about each, 3 ms for 25 of them, before the window shows.
    fn close_gone(&mut self, host: &mut Host<AppState>, gone: &[String]) {
        let unsaved: Vec<&str> = host.app.unsaved_in(&self.folder).collect();
        let gone: Vec<&String> = gone.iter().filter(|path| !unsaved.contains(&path.as_str()) && !self.can_open(path)).collect();
        let elsewhere: Vec<(String, PathBuf)> = self.shown_elsewhere.iter().filter(|(path, _)| gone.contains(&path)).cloned().collect();
        for (path, shown_in) in elsewhere {
            self.close_guest(host, &path, &shown_in);
        }
        let gone: Vec<&String> = gone.into_iter().filter(|path| self.open_files.contains(path)).collect();
        if gone.is_empty() {
            return;
        }
        for path in &gone {
            self.free_page(host, path);
        }
        self.open_files.retain(|path| !gone.contains(&path));
        self.temporary_files.retain(|path| self.open_files.contains(path));
        self.show_open_files(host);
        self.show_file_pages(host, false);
    }

    /// Puts the page as it was left: the selected row, and where the tree
    /// was scrolled to. The open folders are open by now. A file that is
    /// gone is not selected.
    fn show_as_left(&self, host: &mut Host<AppState>, left: &OpenProject) {
        let selected: Option<RowKey> = left.selected.as_deref().map(left_key).filter(|key| self.has_row(key));
        ProjectPage::in_tree(host, |_, host| {
            if let Some(selected) = selected {
                // An error: more than one key, which this is not.
                let _ = host.ui.set_selected(TREE.lists, &[ItemKey::from(&selected)]);
            }
            if let Some(top) = &left.top_row {
                host.ui.set_row_at_top(TREE.lists, &RowAtTop { key: ItemKey::from(&left_key(&top.key)), hidden: Epx(top.hidden_epx) });
            }
        });
    }

    /// Writes how the page is now into the program's state, for the next
    /// start, and for the next time the project is opened after its tab was
    /// closed.
    pub(crate) fn keep(&self, host: &mut Host<AppState>) {
        // Its first rows never came: it is still as it was left.
        if self.left.is_some() {
            return;
        }
        // The tree as it is now. No tree to ask: what was kept of it before
        // stays, where this would keep a project with nothing open in it.
        let tree = ProjectPage::in_tree(host, |_, host| {
            let open: Vec<RowKey> = host.ui.opened_keys(TREE.lists).iter().filter_map(RowKey::of).collect();
            let selected: Option<String> = host.ui.selected_keys(TREE.lists).into_iter().find_map(|key| if let ItemKey::Str(key) = key { Some(key) } else { None });
            let is_scrolled: bool = host.ui.scroll_of(TREE.lists).y > Epx::ZERO;
            let top_row: Option<TopRow> = host.ui.row_at_top(TREE.lists).filter(|_| is_scrolled).and_then(|at| if let ItemKey::Str(key) = at.key { Some(TopRow { key, hidden_epx: at.hidden.0 }) } else { None });
            // Behind another tab the tree has no height, and no row at its top:
            // where it was scrolled to is what was kept as the tab was left.
            let is_seen: bool = host.ui.layout().is_some_and(|layout| layout.rect(TREE.lists).h > Epx::ZERO);
            ((open, selected), (is_seen, top_row))
        });
        let Some(((open, selected), (is_seen, top_row))) = tree else { return };
        let top_row: Option<TopRow> = if is_seen { top_row } else { host.app.tabs.project(&self.folder).and_then(|kept| kept.top_row.clone()) };
        let mut open_folders: Vec<String> = open.iter().filter_map(|key| if let RowKey::File(path) = key { Some(path.clone()) } else { None }).filter(|path| self.is_open_folder_there(path)).collect();
        open_folders.sort();
        let mut open_lists: Vec<String> = open.iter().filter(|key| !matches!(key, RowKey::File(_))).map(|key| key.text()).collect();
        open_lists.sort();
        let mut todo_files: Vec<String> = if open.contains(&RowKey::List(List::Todos)) { self.todo_paths().into_iter().cloned().collect() } else { Vec::new() };
        todo_files.sort();
        let done_todo_files: Vec<String> = todo_files.iter().filter(|path| self.done_todos.contains(*path)).cloned().collect();
        let terminals: Vec<OpenTerminal> = host.app.terminals_of(&self.folder).map(|terminal| terminal.as_open()).collect();
        host.app.keep_project(OpenProject { open_folders, open_lists: Some(open_lists), selected, todo_files, done_todo_files, open_files: self.open_files_to_keep(), terminals, temporary_files: self.temporary_files.clone(), files_without_preview: self.files_without_preview.clone(), top_row, layout: host.ui.save_layout(), last_look: self.look_to_keep(), create: self.create.clone(), is_tree_hidden: self.tree_button.is_tree_hidden, ..OpenProject::new(self.folder.clone()) });
    }

    /// The open files as the next start opens them: the panes here, guests
    /// too, then this project's panes that are guests in other projects'
    /// pages.
    ///
    /// Needed for the latter so such a pane is open here once the page that
    /// has it is not (`OpenTabs::shown_elsewhere`): without it a terminal at
    /// work had no pane then.
    fn open_files_to_keep(&self) -> Vec<String> {
        // The tree's pane is no open file: its page writes it by itself.
        self.open_files.iter().chain(self.shown_elsewhere.iter().map(|(path, _)| path).filter(|path| *path != TREE_PATH)).cloned().collect()
    }

    /// Closes each guest here whose terminal ended with nothing to say, as
    /// its pane closes in its own project.
    ///
    /// Needed here too because the page of its own project hears of no end
    /// while another project's tab is picked.
    fn follow_guests(&mut self, host: &mut Host<AppState>) {
        if self.guests.is_empty() {
            return;
        }
        let has_ended = |path: &&String| match PaneKind::of(path) {
            PaneKind::Guest { path: own, .. } => terminal_of_path(own).is_some_and(|id| host.app.terminals.iter().find(|terminal| terminal.id == id).is_none_or(|terminal| terminal.run() == Run::Ended(String::new()))),
            _ => false,
        };
        let ended: Vec<String> = self.guests.keys().filter(has_ended).cloned().collect();
        for path in ended {
            self.close_pane(host, &path);
        }
    }

    /// What the next start shows in "Working on" until its own look: the
    /// sessions that run now, and the conversations used last. `None` for a
    /// project with none.
    fn look_to_keep(&self) -> Option<Look> {
        if self.live.is_empty() && self.kept.is_empty() {
            return None;
        }
        let mut kept: Vec<Kept> = self.kept.clone();
        kept.sort_by_key(|kept| std::cmp::Reverse(kept.last_used));
        kept.truncate(CONVERSATIONS_FOR_THE_FIRST_FRAME);
        Some(Look { live: self.live.clone(), kept })
    }

    /// Whether the open folder at `path` is among the rows, or lies under
    /// a closed one, where the rows do not say.
    ///
    /// Needed because the tree keeps an open row's path when the folder is
    /// deleted: the file would list folders of years ago.
    fn is_open_folder_there(&self, path: &str) -> bool {
        self.rows.iter().any(|row| row.path == path) || !self.rows.iter().any(|row| folder_of(&row.path) == folder_of(path))
    }
}

impl ProjectPage {
    /// Reads the project the first time, on a thread, and hears of each
    /// change in its folder from then on. Nothing once it did.
    ///
    /// Needed apart from `loaded`: a start makes the page of every open
    /// project, and those that nobody sees would read their folders while the
    /// window waits for the rows of the one in view. With eight projects open
    /// its first frame came 7 ms later.
    fn start_first_read(&mut self, host: &mut Host<AppState>) {
        let Some(FirstRead { open, top, asked_about }) = self.first_read.take() else { return };
        self.reading = Some((Reading::shown(self.ai_folders.clone(), open, top, self.todos_before.clone(), asked_about), self.reads_of_rows));
        host.files.watch(&self.folder);
        for folder in self.ai_folders.system_parts().into_iter().filter(|folder| folder.is_dir()) {
            host.files.watch(folder);
        }
    }

    /// The project comes into view: its page works on now, before the frame that
    /// draws it.
    ///
    /// Needed because a page whose box is not drawn gets no `frame`, and hears
    /// `show` after its own layout was due: a project opened on Home showed an
    /// empty tree for a frame, and then its rows from the top.
    pub(crate) fn come_into_view(&mut self, host: &mut Host<AppState>) {
        self.is_in_view = true;
        self.work_on(host);
    }

    /// Whether a pane of this page shows though its tab may not be picked:
    /// in a window of its own, or as a guest in another project's page.
    fn shows_elsewhere(&self, host: &Host<AppState>) -> bool {
        !self.shown_elsewhere.is_empty() || host.ui.runtime.has_pane_windows()
    }

    /// What the page does at each frame: gives the panes that came to show
    /// their files' pages, takes what was read, looks through the whole
    /// project when that is due, counts the saved files a frame had no time
    /// for yet, and follows the sessions, the terminals, the chats and what
    /// runs live.
    ///
    /// Needed apart from `Page::frame` because a page whose tab is not
    /// picked gets no frame, and a pane of it may still show
    /// (`work_on_unseen`).
    fn work_on(&mut self, host: &mut Host<AppState>) {
        self.start_first_read(host);
        // Rules and skills Storvald took from GitHub, or took back.
        if SETS.version() != self.set_version {
            self.set_version = SETS.version();
            self.ai_files = AiFiles::read(&self.ai_folders);
            self.show_rows(host);
            self.show_open_files(host);
        }
        if let Some(level) = self.tabs_zoom.due(&host.app.settings.zoom) {
            host.ui.set_dock_strips(NAMES.panes, prop::ZOOM, level);
        }
        self.follow_naming(host);
        self.follow_question(host);
        self.follow_deletes(host);
        self.follow_show_in_folder(host);
        self.follow_unsaved(host);
        self.follow_wrap(host);
        self.follow_guests(host);
        self.show_file_pages(host, false);
        if let Some((reading, reads_of_rows)) = self.reading.take() {
            let is_first_wait: bool = !self.has_waited;
            self.has_waited = true;
            match reading.take(if is_first_wait { host.app.longest_wait_for(WAIT_FOR_ROWS) } else { Duration::ZERO }) {
                Some(read) => self.take(host, read, &reading, reads_of_rows),
                None => {
                    self.reading = Some((reading, reads_of_rows));
                    // A drive that is slow or gone: the lists show, and Files
                    // says that it is read.
                    if is_first_wait {
                        self.show_rows(host);
                    }
                }
            }
        } else if self.is_look_due {
            self.is_look_due = false;
            self.saved_since.clear();
            self.reading = Some((Reading::everything(self.ai_folders.clone(), ProjectPage::open_folders(host)), self.reads_of_rows));
        }
        self.follow_find(host);
        if !self.to_count.is_empty() {
            let counted: Vec<String> = self.count_for(COUNT_A_FRAME);
            self.show_counts(host, &counted);
        }
        // The first rows come first: what Storvald kept shows while the first
        // look at the sessions runs.
        if self.left.is_none() {
            self.say_first_message(host);
            self.follow_sessions(host);
            self.follow_terminals(host);
            self.follow_chats(host);
            self.follow_live_run(host);
        }
    }
}

/// Tells the page of its project of each guest that closed while that page's
/// function ran (`AppState::closed_guests`). Called at the start of a frame.
///
/// Needed because a page whose function runs is not reached: a press in a
/// tree that is a guest opened a file in the place of the one before, and
/// the project of both took the closed one for one that shows.
pub(crate) fn hand_on_closed_guests(host: &mut turbodot::AppHost<'_, AppState>) {
    for (project, path) in std::mem::take(&mut host.app.closed_guests) {
        host.with_every_page(|page: &mut ProjectPage, host| {
            if page.folder != project {
                return;
            }
            let Some(shown_in) = page.shown_in(&path) else { return };
            // Opened there again since?
            let (guest, mut is_there): (String, bool) = (guest_path(&project, &path), false);
            ProjectPage::with_project_page(host, &shown_in, |page, _| is_there = page.open_files.contains(&guest));
            if !is_there {
                page.guest_closed(host, &path);
            }
        });
    }
}

/// Has the page of each project work on (`ProjectPage::work_on`) whose tab
/// is not picked while a pane of it shows: in a window of its own, or as a
/// guest in another project's page; or while the Ctrl+P box waits for its
/// files. Called at the start of a frame, before any page's own `frame`.
///
/// Needed because such a page gets no `frame`: the pane "Project" in a
/// window of its own kept the row of a terminal that had ended, and its
/// sessions said what they did when the tab was left.
pub(crate) fn work_on_unseen(host: &mut turbodot::AppHost<'_, AppState>) {
    // Every open project shows: each page has its own `frame`.
    let tabs: &OpenTabs = &host.app.tabs;
    if tabs.projects.iter().all(|project| tabs.is_shown(&project.folder)) {
        return;
    }
    host.with_every_page(|page: &mut ProjectPage, host| {
        if !std::mem::take(&mut page.had_frame) && (page.shows_elsewhere(host) || page.is_asked_for_files) {
            page.work_on(host);
        }
    });
}

impl Page<AppState> for ProjectPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Writes the project's name and its folder's path, opens the lists, the
    /// folders and the files that were open, each pane where it was left, and
    /// starts to read what the folders hold, when its tab is picked. An open
    /// file that is gone is left out, unless typing in it was kept.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.is_in_view = host.app.tabs.is_shown(&self.folder);
        self.show_tab_style(host);
        self.shows_folder_names = host.app.settings.shows_folder_names_in_tabs;
        self.is_wrap_lit = host.app.settings.wraps_lines;
        self.ai_folders.system = host.app.claude_folder.clone();
        // Those that ended while the project's tab was closed.
        host.app.terminals.retain(|terminal| terminal.project != self.folder || !terminal.has_ended());
        self.terminals = host.app.terminals_of(&self.folder).cloned().collect();
        self.asleep_terminals = self.terminals.iter().filter(|terminal| terminal.is_asleep()).count();
        let mut asked_about: Vec<String> = Vec::new();
        // The folders that are open in the tree.
        let mut open_folders: HashSet<String> = HashSet::new();
        // The sessions of the last look, until a look of this run replaces them.
        if let Some(look) = self.left.as_mut().and_then(|left| left.last_look.take()) {
            (self.live, self.kept) = (look.live, look.kept);
        }
        if let Some(left) = &self.left {
            let lists: Vec<RowKey> = left.open_lists.as_ref().map_or_else(|| vec![RowKey::List(List::WorkingOn), RowKey::List(List::Files)], |lists| lists.iter().filter_map(|key| RowKey::of_text(key)).collect());
            self.open_rows_left = lists.iter().map(ItemKey::from).chain(left.open_folders.iter().map(|path| ItemKey::from(&RowKey::File(path.clone())))).collect();
            open_folders = left.open_folders.iter().cloned().collect();
            host.ui.restore_layout(&left.layout);
            let app: &AppState = host.app;
            self.shown_elsewhere = app.tabs.shown_elsewhere(&self.folder).into_iter().filter(|(path, _)| ProjectPage::is_pane_there(app, &self.folder, path)).collect();
            self.open_files = left.open_files.iter().filter(|path| ProjectPage::is_pane_there(app, &self.folder, path) && self.shown_in(path).is_none()).cloned().collect();
            if self.open_files.iter().any(|path| path == LIVE_PATH) || self.shown_in(LIVE_PATH).is_some() {
                host.app.open_live_run(&self.folder, &self.live_programs);
            }
            for path in self.open_files.iter().filter(|path| matches!(PaneKind::of(path), PaneKind::Guest { .. })) {
                let look: PaneLook = self.ask_for_look(host, path);
                self.guests.insert(path.clone(), look);
            }
            asked_about = self.open_files.iter().chain(self.shown_elsewhere.iter().map(|(path, _)| path)).filter(|path| !is_carried(path) && PaneKind::of(path) == PaneKind::File).cloned().collect();
            // One that is gone too: what was typed in it is all there is.
            let unsaved: Vec<String> = host.app.unsaved_in(&self.folder).map(str::to_string).collect();
            for path in &unsaved {
                if !self.open_files.contains(path) && self.shown_in(path).is_none() {
                    self.open_files.push(path.clone());
                }
            }
            self.temporary_files = left.temporary_files.iter().filter(|path| self.open_files.contains(path) && !unsaved.contains(path)).cloned().collect();
            // The tree comes back on the file it was left on: a press in
            // that file's pane leaves it there.
            self.file_in_use = left.selected.as_deref().map(left_key).and_then(|key| key.path().map(str::to_string));
            // Each `.gogo` file as it was left, whatever the settings say of one
            // that opens.
            self.files_without_preview = left.files_without_preview.iter().filter(|path| self.open_files.contains(path)).cloned().collect();
            self.show_open_files(host);
            self.show_file_pages(host, true);
        }
        let top: Option<String> = self.left.as_ref().and_then(|left| left_key(&left.top_row.as_ref()?.key).path().map(str::to_string));
        self.first_read = Some(FirstRead { open: open_folders, top, asked_about });
        if self.is_in_view {
            self.start_first_read(host);
        }
        // The tree's page (`project_tree_page`), in the pane "Project". It
        // is made once this function has returned, so it starts with what
        // is known now. A tree in another project's page is made there.
        let is_tree_here: bool = self.shown_in(TREE_PATH).is_none();
        ProjectPage::set_tree_shown(host, is_tree_here && !self.tree_button.is_tree_hidden);
        if is_tree_here {
            let (home, start): (ChildPageBoxId, TreeStart) = self.tree_start(host);
            host.nav.show_child_page(NAMES.tree, TREE_KEY, move || ProjectTreePage::new(home, start));
        }
    }

    /// The tab is picked, or Settings closed: the sessions are followed again,
    /// and the page says what the settings now ask for.
    ///
    /// Gotcha: a page hears this as it is made too, also behind another tab
    /// (`ShellPage::show_projects`): its project does not show then.
    fn show(&mut self, host: &mut Host<AppState>) {
        self.is_in_view = host.app.tabs.is_shown(&self.folder);
        // Its panes' pages, in the first frame: a start made none.
        self.show_file_pages(host, false);
        if let Some(level) = self.tabs_zoom.due(&host.app.settings.zoom) {
            host.ui.set_dock_strips_instant(NAMES.panes, prop::ZOOM, level);
        }
        self.show_own_sources(host);
        self.show_folder_names(host);
    }

    /// The page works on (`work_on`). The first frame waits for the first
    /// rows, so the page opens with its tree in it (`WAIT_FOR_ROWS`).
    ///
    /// Gotcha: called at a start for a project behind another tab too, until the
    /// first layout says that its box is not drawn. Such a project reads
    /// nothing yet.
    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        self.follow_project_in_use(host);
        self.follow_find_hint(host, dt_sec);
        if self.is_in_view {
            self.had_frame = true;
            self.work_on(host);
        }
    }

    fn needs_frames(&self, app: &AppState) -> bool {
        self.is_reading() || self.is_find_hint_shown() || self.are_dots_stale(app) || self.is_wrap_lit != app.settings.wraps_lines
    }

    /// Ctrl+P: a file of any open project by letters of its name. Alt+Left goes back
    /// to where the person was before a jump, Alt+Right forward again. Ctrl+F in a
    /// pane with nothing to find in says where the next one leads, and
    /// Ctrl+Shift+F finds in all files of the project.
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        if mods == Mods::ALT && matches!(key, Key::Left | Key::Right) {
            self.walk_jumps(host, key == Key::Left);
            return true;
        }
        match FindKey::of(key, mods) {
            Some(FindKey::Here) => self.find_in_pane(host),
            Some(FindKey::InAllFiles) => self.find_in_all_files(host, ""),
            // Two projects show and the person is in none of them yet: the window's
            // own page lists the files of both alike.
            None if is_go_to_key(key, mods) && (host.has_keyboard() || host.app.tabs.shown.len() < 2) => self.open_go_to(host),
            None => return false,
        }
        true
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
        self.fit_tree_button(host, layout);
    }

    /// Back (Esc) closes the Ctrl+P box, the question before a delete, or the
    /// field for a name.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.shows_go_to {
            self.close_go_to(host);
        } else if !self.drop_question(host) && !self.close_name(host) {
            return Back::Leave;
        }
        Back::Stay
    }

    /// Something in the project changed on the disk. A saved todo file is
    /// counted again, and its folders with it; a file or a folder that came
    /// or went where the tree shows its neighbours has the open folders
    /// read again; a folder that came is looked through.
    ///
    /// What git ignores costs a look at its name: a build writes thousands
    /// of files nobody sees.
    fn files_changed(&mut self, host: &mut Host<AppState>, changed: &[PathBuf]) {
        let mut is_tree_changed: bool = false;
        let mut is_file_gone: bool = false;
        let mut are_ai_files_changed: bool = false;
        let mut are_sessions_changed: bool = false;
        for path in changed {
            let Some(key) = key_of(&self.folder, path) else {
                // One of the person's own rules, memory or skills.
                if self.ai_folders.system.as_ref().is_some_and(|system| path.starts_with(system)) {
                    are_ai_files_changed = true;
                    self.tell_open_files(host, &path_text(path));
                }
                continue;
            };
            // Storvald's own writes, a line at a time: no list shows the file.
            if session_of_chat(&key).is_some() {
                continue;
            }
            self.tell_open_files(host, &key);
            if key == run_command::FILE {
                self.show_run(host, run_command::of(&self.folder));
            }
            are_ai_files_changed |= AiFiles::is_one(&key);
            are_sessions_changed |= is_in(&key, ".storvald/sessions") && (key.ends_with("/session.json") || !path.exists());
            // The project's own folder: the watch has begun, or the OS lost
            // count of what changed.
            if key.is_empty() {
                self.is_look_due = true;
                continue;
            }
            if is_in(&key, LEFT_OUT) {
                continue;
            }
            if LiveProgram::is_told_by(&key) {
                self.set_live_programs(host, LivePrograms::of(&self.folder));
            }
            host.app.note_saved(&self.folder, &key);
            let folder: &str = folder_of(&key);
            let is_looked_into: bool = self.todo_files.as_ref().is_some_and(|todo_files| todo_files.folders.contains(folder));
            let was_listed: bool = self.is_listed(&key);
            let is_shown: bool = folder.is_empty() || ProjectPage::is_open(host, &RowKey::File(folder.to_string()));
            if !is_looked_into && !is_shown {
                // The project was not looked through yet: the look that runs
                // may have read this file before.
                self.is_look_due |= self.todo_files.is_none() && is_todo_file(&key);
                continue;
            }
            let (is_there, is_folder): (bool, bool) = std::fs::metadata(path).map_or((false, false), |is| (true, is.is_dir()));
            // A file that came where the look went: git does not ignore its
            // folder.
            if is_there && !is_folder && is_looked_into && let Some(todo_files) = &mut self.todo_files {
                // Git may ignore this one by its own name (`CLAUDE.local.md`),
                // and the side pane says whether it does: a look finds out.
                if AiFiles::is_one(&key) {
                    self.is_look_due |= !todo_files.every_file.contains(&key);
                } else {
                    todo_files.every_file.insert(key.clone());
                }
            }
            let is_known: bool = self.todo_files.as_ref().is_some_and(|todo_files| todo_files.files.contains(&key));
            // The look that runs may have passed by here before.
            self.is_look_due |= self.reading.is_some() && is_looked_into && !is_there;
            if is_there && !is_folder && is_todo_file(&key) {
                self.saved_since.insert(key.clone());
                // New: git may ignore it, which a look through says.
                self.is_look_due |= is_looked_into && !is_known;
                if !self.to_count.contains(&key) {
                    self.to_count.push_back(key.clone());
                }
            }
            if key.rsplit('/').next() == Some(".gitignore") {
                self.passed.clear();
                self.is_look_due = true;
            }
            if !is_there {
                self.counted.retain(|file, _| !is_in(file, &key));
                self.to_count.retain(|file| !is_in(file, &key));
                if let Some(todo_files) = &mut self.todo_files {
                    let before: usize = todo_files.files.len();
                    todo_files.files.retain(|file| !is_in(file, &key));
                    todo_files.folders.retain(|folder| !is_in(folder, &key));
                    todo_files.every_file.retain(|file| !is_in(file, &key));
                    is_file_gone |= todo_files.files.len() != before;
                }
            } else if is_folder && is_looked_into && self.todo_files.as_ref().is_some_and(|todo_files| !todo_files.folders.contains(&key)) {
                // A folder that came, with files in it the OS need not name.
                self.is_look_due |= self.passed.insert(key.clone());
            }
            let is_listed: bool = self.is_listed(&key);
            if was_listed || is_listed {
                self.note_changed_for_find(was_listed != is_listed);
            }
            if is_shown {
                is_tree_changed |= match self.rows.iter().find(|row| row.path == key) {
                    Some(row) => !is_there || row.is_file == is_folder,
                    None => is_there,
                };
            }
        }
        if is_file_gone {
            self.sum_folders();
        }
        // A read that runs may have passed them before they changed.
        self.is_look_due |= are_ai_files_changed && self.reading.is_some();
        if self.left.is_some() {
            // Its first rows come in a moment, and are handed then. They
            // may be older than this change.
            self.is_look_due |= is_tree_changed;
            return;
        }
        let mut are_rows_changed: bool = is_file_gone;
        if are_sessions_changed {
            let sessions: Vec<Session> = sessions_of(&self.folder);
            are_rows_changed |= sessions != self.sessions;
            self.sessions = sessions;
        }
        if are_ai_files_changed {
            let ai_files: AiFiles = AiFiles::read(&self.ai_folders);
            are_rows_changed |= ai_files != self.ai_files;
            self.ai_files = ai_files;
        }
        if is_tree_changed {
            self.read_rows(host);
            return;
        }
        if are_rows_changed {
            self.show_rows(host);
        }
        if !self.to_count.is_empty() {
            let counted: Vec<String> = self.count_for(COUNT_A_FRAME);
            self.show_counts(host, &counted);
        }
    }

    /// Another page shows in its place (another tab is picked), the window
    /// loses the keyboard, or closes: how the page is now is kept.
    fn covered(&mut self, host: &mut Host<AppState>) {
        self.keep(host);
        self.is_in_view = false;
        self.watch = None;
    }

    /// The project's tab was closed: its terminals at rest end. One at work
    /// goes on, and has its row again when the project is opened.
    fn left(&mut self, host: &mut Host<AppState>) {
        // Its panes that are guests in another project's page close with it.
        for (path, shown_in) in std::mem::take(&mut self.shown_elsewhere) {
            let guest: String = guest_path(&self.folder, &path);
            ProjectPage::with_project_page(host, &shown_in, |page, host| page.close_pane(host, &guest));
        }
        // Another project's panes, guests here, go home, in their order.
        for path in self.open_files.iter().filter(|path| self.guests.contains_key(*path)) {
            if let PaneKind::Guest { path: own, project } = PaneKind::of(path) {
                let shows_preview: bool = !self.files_without_preview.contains(path);
                ProjectPage::with_project_page(host, Path::new(project), |page, host| page.take_guest_back(host, own, shows_preview));
            }
        }
        for terminal in self.terminals.iter().filter(|terminal| self.is_at_rest(host, terminal)) {
            terminal.close();
        }
        host.app.terminals.retain(|terminal| terminal.project != self.folder || !terminal.has_ended());
        host.app.end_live_run(&self.folder);
    }

    fn focus_lost(&mut self, host: &mut Host<AppState>) {
        self.keep(host);
        if let Some(watch) = &self.watch {
            watch.set_away(true);
        }
    }

    fn quitting(&mut self, host: &mut Host<AppState>) {
        self.keep(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // The path of the file whose pane the button is in: its row's
            // key.
            Handler::PathCopied(_) => {
                if let Some(ItemKey::Str(path)) = host.ui.runtime.item_key(&host.ui.page, event.node) {
                    let path: String = project_and_path(path, &self.folder).1.to_string();
                    host.platform.copy_text(&path);
                }
            }
            // For every open file, and those opened next.
            Handler::WrapToggled(_, wraps) => {
                if let Err(why) = host.app.set_wraps_lines(wraps) {
                    self.say(host, &why);
                }
            }
            // For the file whose pane the button is in: its row's key.
            Handler::PreviewToggled(_, shows) => {
                if let Some(ItemKey::Str(path)) = host.ui.runtime.item_key(&host.ui.page, event.node) {
                    let path: String = path.clone();
                    self.set_preview(host, path, shows);
                }
            }
            Handler::PaneKept(Pane::File(ItemKey::Str(path))) => self.keep_file(host, &path),
            Handler::PaneKept(_) => {}
            Handler::TabsZoomed => host.app.take_zoom(zoom_parts::TABS, event.kind),
            Handler::TreeButtonPressed(shows) => self.press_tree_button(host, shows),
            Handler::NewChatPressed => self.open_new_tab(host, NewTab::Chat),
            Handler::NewTerminalPressed => self.open_new_tab(host, NewTab::Terminal),
            // Another pane put in use: a tab picked by a click or a key, a
            // press in the pane or on its picked tab in another group. The
            // tree shows its file when that is another file.
            Handler::PanePicked(Pane::File(ItemKey::Str(path))) => {
                self.forget_where_find_began();
                if self.file_in_use.as_ref() != Some(&path) {
                    self.show_in_tree(host, &path);
                }
                self.give_keyboard(host, &path);
            }
            Handler::PanePicked(_) => {}
            // A tab's own button, Ctrl+W, the mouse's middle button. One
            // that cannot be saved stays, and says why.
            Handler::PaneClosed(Pane::File(ItemKey::Str(path))) => {
                if !self.save_file(host, &path) {
                    host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::Str(path)));
                    return;
                }
                self.close_pane(host, &path);
                self.follow_terminals(host);
            }
            // The side pane never closes.
            Handler::PaneClosed(_) => {}
            // A pane of another project's page, let go over these panes.
            Handler::PanesArrived => self.take_panes_from_outside(host),
        }
    }
}

impl ProjectPage {
    /// Takes what the tree's page noted for this page (`project_tree_page`):
    /// that it is made, or what the person did in it.
    pub(crate) fn take_tree_note(&mut self, host: &mut Host<AppState>, what: TreeNoted) {
        match what {
            // What this page wrote before the tree's page was there.
            TreeNoted::Made => {
                self.show_own_sources(host);
                let command: Option<String> = self.run_command.take();
                self.show_run(host, command);
                if self.left.is_none() {
                    self.show_rows(host);
                }
            }
            TreeNoted::Heard(heard, kind) => self.handle_tree(host, heard, kind),
            TreeNoted::FindAsked => self.find_in_all_files(host, ""),
            TreeNoted::FindLeft => self.leave_find(host),
        }
    }

    /// What the person did in the tree: `heard`, as the tree's page file
    /// names it, with what came with it.
    fn handle_tree(&mut self, host: &mut Host<AppState>, heard: TreeHandler, kind: EventKind) {
        self.is_opening_from_tree = true;
        self.carry_out_in_tree(host, heard, kind);
        self.is_opening_from_tree = false;
    }

    /// `handle_tree`, between the two marks that what opens was asked for in
    /// the tree (`is_opening_from_tree`).
    fn carry_out_in_tree(&mut self, host: &mut Host<AppState>, heard: TreeHandler, kind: EventKind) {
        match heard {
            // A folder opened: it is open in the tree already, so the
            // rows read now show under it in this frame.
            TreeHandler::RowOpened(key, true) => {
                if let Some(RowKey::File(_)) = RowKey::of(&key) {
                    self.read_rows(host);
                }
                if let Some(key) = RowKey::of(&key) {
                    self.open_rows_alone(host, &key);
                }
            }
            // A list or a group opened: the tree has its rows already. A row
            // closed: the tree has folded the rows in it away.
            TreeHandler::RowOpened(_, false) => {}
            TreeHandler::ProjectPathCopied => host.platform.copy_text(&self.folder.display().to_string()),
            // A tap or Enter on a row: a file opens. A row that holds others
            // has opened or closed already.
            TreeHandler::RowPressed(key) => {
                self.say(host, "");
                match RowKey::of(&key) {
                    Some(RowKey::PrivateNote) => self.show_private_files(host),
                    Some(RowKey::NewSession) => drop(self.start_session(host)),
                    Some(key @ (RowKey::Session(_) | RowKey::EarlierSession(_) | RowKey::Conversation(_))) => self.show_session(host, &key),
                    Some(RowKey::Create) => self.open_create(host),
                    Some(RowKey::NewTerminal) => self.open_shell(host),
                    Some(RowKey::LiveRun) => self.open_live(host),
                    Some(RowKey::Terminal(id)) => self.show_terminal(host, id),
                    Some(key) => {
                        if let Some(path) = key.path().filter(|_| self.side_rows.iter().any(|row| row.is_leaf && row.key == key)) {
                            self.open_file(host, path.to_string());
                        }
                    }
                    None => {}
                }
            }
            // The menu of a row of Files, or an item's keys on the picked row.
            TreeHandler::NewFile(key) => self.ask_for_new(host, &key, Made::File),
            TreeHandler::NewFolder(key) => self.ask_for_new(host, &key, Made::Folder),
            TreeHandler::RenameFile(key) => self.ask_to_rename(host, &key),
            TreeHandler::DeleteFile(key) => self.ask_to_delete(host, &key),
            TreeHandler::ShowInFolder(key) => self.show_in_folder(host, &key),
            TreeHandler::CopyPath(key) => self.copy_path(host, &key),
            TreeHandler::NameTyped(_) => self.check_name(host),
            TreeHandler::NameKey(_) => self.name_key(host, kind),
            TreeHandler::DeleteAnswered => self.delete_asked(host),
            TreeHandler::DeleteDropped => {
                self.drop_question(host);
            }
            TreeHandler::SettingsOpened => SettingsPage::show_in_window(host),
            TreeHandler::RunPressed => self.run(host),
            TreeHandler::NeededGot => needed::get(host, self.needed(host.app)),
            TreeHandler::NeededLookedFor => host.app.look_for_needed(true),
            TreeHandler::MemoryKeptInside => self.keep_memory(host),
            TreeHandler::MemoryLeftOutside => {
                ProjectPage::in_tree(host, |_, host| host.ui.set_visible(TREE.memory_question, false));
                if let Err(why) = host.app.note_set_up(&self.folder, true) {
                    self.say(host, &why);
                }
            }
            // The second press of two on a row: the first opened the file.
            TreeHandler::RowKept(key) => {
                if let Some(path) = RowKey::of(&key).and_then(|key| self.path_of_row(&key)) {
                    self.keep_file(host, &path);
                }
            }
            TreeHandler::FindTyped => self.take_words_to_find(host),
            TreeHandler::FindKey => self.find_key(host, kind),
            TreeHandler::FoundPressed(key) => self.open_found(host, &key, false),
            TreeHandler::FoundKept(key) => self.keep_found(host, &key),
            // The field's `change`: its words were taken as they were typed.
            TreeHandler::FindWords => {}
            // The tree's page takes its own zoom, clears the box that finds, and
            // starts a row's drag.
            TreeHandler::TreeZoomed | TreeHandler::FindCleared | TreeHandler::RowDraggedOut(..) => {}
        }
    }
}
