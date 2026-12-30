//! The programs Storvald works with beside its own window: `claude`, and
//! terminals.
//!
//! Needed behind one trait (`Programs`) so a page starts none itself: a test
//! says which sessions run and sees what was started, with no window on the
//! screen and no use of the person's plan.

use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock, PoisonError};

use turbodot::recycle_bin::{self, NotPut};

use crate::cannot::{cannot, name_at};
use crate::claude_code::{LiveSession, ProgramStart, RunsIn, editor_named, find_claude, left_out_of, own_variables, parse_sessions};
use crate::live_program::{RinkoPlaces, find_rinko};
use crate::needed::{self, Needed};
use crate::own_build;
pub use crate::keeper::KeptRun;

/// What a program started with `Programs::start_piped` said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromProgram {
    /// A line it wrote.
    Line(String),
    /// A line it wrote that a window before this one took in already: heard
    /// again after a restart (`Programs::attach_piped`), to know where the
    /// program is, and kept nowhere a second time.
    Again(String),
    /// Every line heard again was handed on: what comes now is new.
    CaughtUp,
    /// It has ended, or never started. Not empty: why, when that was no
    /// plain end.
    Ended(String),
}

/// What hears such a program, on a thread of its own.
pub type HearProgram = Box<dyn FnMut(FromProgram) + Send>;

/// How many letters a console shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsoleSize {
    pub columns: u16,
    pub lines: u16,
}

/// What a program on a console (`Programs::start_on_console`) said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromConsole {
    /// Letters, and what a terminal does: colors, places, questions.
    Wrote(Vec<u8>),
    /// It has ended. Not empty: why, when that was no plain end.
    Ended(String),
}

/// What hears such a program, on a thread of its own.
pub type HearConsole = Box<dyn FnMut(FromConsole) + Send>;

/// The console a program runs on. Dropped, it closes, and the program ends
/// with all it started there.
pub trait Console: Send {
    /// The program's id.
    fn pid(&self) -> u32;

    /// Hands the program `bytes`, as its keyboard does.
    fn write(&self, bytes: Vec<u8>);

    fn resize(&self, size: ConsoleSize);

    /// Whether it writes all of its screen again after `resize`. Windows'
    /// console does.
    fn shows_itself_again(&self) -> bool;
}

/// What a page asks of the programs beside Storvald.
///
/// WARNING: `claude` and `sessions` read the disk and wait for a program:
/// call them on a thread, but for a person's press.
pub trait Programs: Send + Sync {
    /// Where the person's `claude` is. `None`: it is not installed.
    fn claude(&self) -> Option<PathBuf>;

    /// Where Rinko is, which runs a project live (`live_program::find_rinko`).
    /// `None`: it is not on this PC.
    fn rinko(&self, places: RinkoPlaces<'_>) -> Option<PathBuf>;

    /// Whether `needed` is on this PC.
    ///
    /// WARNING: looks through every folder of the `PATH`, which may lie on a
    /// drive that sleeps: call it on a thread.
    fn has(&self, needed: Needed) -> bool;

    /// Has the looks after it find what was installed since Storvald started
    /// (`needed::follow_path_of_pc`).
    fn follow_path_of_pc(&self) {}

    /// Makes `folder` a Git repository.
    ///
    /// Returns why it is none, in words for the person.
    fn make_repository(&self, folder: &Path) -> Result<(), String>;

    /// Fetches the folder `folder` of the Git repository at the address
    /// `repository`, as it is now, to `into/<folder>`. `into` is a new folder.
    ///
    /// Returns why not, in words for the person.
    ///
    /// WARNING: waits for the network: call it on a thread.
    fn fetch_folder(&self, repository: &str, folder: &str, into: &Path) -> Result<(), String>;

    /// Every session of Claude Code that runs on this PC, the last one
    /// started first.
    ///
    /// Returns why there is no list.
    fn sessions(&self) -> Result<Vec<LiveSession>, String>;

    /// Starts what the programs run in (`keeper`), when that does not run yet.
    ///
    /// Returns why it did not start, in words for the person.
    ///
    /// Needed before `start_piped` on the thread of a window, which would wait
    /// for it there. WARNING: can take seconds: call it on a thread.
    fn get_ready(&self) -> Result<(), String> {
        Ok(())
    }

    /// Starts `start` on a console of its own, `size` large, and calls `hear`
    /// with what it writes and with its end, on a thread. It ends with
    /// Storvald, however that ends. `key`: what a window after a restart
    /// knows it by (`attach_console`).
    ///
    /// Returns the console, or why the program did not start.
    fn start_on_console(&self, key: &str, start: &ProgramStart, size: ConsoleSize, hear: HearConsole) -> Result<Box<dyn Console>, String>;

    /// The ids of the programs over the one with the id `pid`: the one that
    /// started it, the one that started that, and so on.
    fn programs_over(&self, pid: u32) -> Vec<u32>;

    /// Whether the program with the id `pid` has started one that still runs.
    ///
    /// Needed to tell a shell at rest from one with a command at work.
    fn has_started_any(&self, pid: u32) -> bool;

    /// Brings the window the program with the id `pid` shows in to the
    /// front: its own, else the one of the editor it runs in. Of an editor's
    /// windows, the one with `folder` open.
    ///
    /// Returns false when there is none Storvald can find.
    fn show_window(&self, pid: u32, folder: &Path) -> bool;

    /// Starts `start` with no window, and calls `hear` with each line it
    /// writes and with its end. It ends with Storvald, however that ends.
    /// `key`: what a window after a restart knows it by (`attach_piped`).
    ///
    /// Returns at once what its lines go to it through: the program starts on
    /// a thread, which can take a tenth of a second. Dropped, the program
    /// hears that no more comes, and ends.
    fn start_piped(&self, key: &str, start: ProgramStart, hear: HearProgram) -> Sender<String>;

    /// Whether the programs started here go on while Storvald restarts for an
    /// update (`keeper`). False: they end with the window.
    fn outlive_a_restart(&self) -> bool {
        false
    }

    /// The programs of an earlier window that run on, by their keys.
    ///
    /// WARNING: may wait for another process, a few milliseconds: call it on a
    /// thread.
    fn kept(&self) -> Vec<KeptRun> {
        Vec::new()
    }

    /// Hears again the program on a console that an earlier window started as
    /// `key`, and runs on. `hear` gets what it wrote last first: its screen.
    ///
    /// Returns its console and its size; `None` when no such program runs.
    fn attach_console(&self, key: &str, hear: HearConsole) -> Option<(Box<dyn Console>, ConsoleSize)> {
        let _ = (key, hear);
        None
    }

    /// Hears again the program with lines that an earlier window started as
    /// `key`, and runs on. `hear` gets the lines of its turn that the earlier
    /// window took in as `FromProgram::Again`, then `FromProgram::CaughtUp`,
    /// then what is new.
    ///
    /// Returns what its lines go to it through, and what the earlier window
    /// kept of it (`keep_note`); `None` when no such program runs.
    fn attach_piped(&self, key: &str, hear: HearProgram) -> Option<(Sender<String>, serde_json::Value)> {
        let _ = (key, hear);
        None
    }

    /// Keeps `note` of the program `key` for a window after a restart: what
    /// this one knows of it that its lines do not say.
    fn keep_note(&self, key: &str, note: serde_json::Value) {
        let _ = (key, note);
    }

    /// The lines the program `key` wrote so far are not needed again: a turn
    /// is over.
    fn turn_over(&self, key: &str) {
        let _ = key;
    }

    /// The window closes. `ends_all`: for good, and every program ends; else
    /// it opens again, after an update or a change of the Storvald that runs
    /// live, and those that outlive it go on.
    fn leave(&self, ends_all: bool) {
        let _ = ends_all;
    }

    /// Whether what is deleted at `place` goes into a recycle bin: the person
    /// is told before they say yes.
    fn has_bin(&self, place: &Path) -> bool;

    /// Puts the file or the folder at `place` into the PC's recycle bin.
    ///
    /// Returns why it stays where it is, "" when the person said no to the
    /// OS's own question.
    ///
    /// WARNING: waits until it is there, seconds for a large folder: call it
    /// on a thread.
    fn put_in_bin(&self, place: &Path) -> Result<(), String>;

    /// Deletes it where there is no bin. On a thread, as `put_in_bin`.
    ///
    /// Returns why it is still there.
    fn delete_for_good(&self, place: &Path) -> Result<(), String>;

    /// Shows the file or the folder at `place` in the PC's file manager
    /// (`show_in_folder`). On a thread, as `put_in_bin`.
    ///
    /// Returns why not.
    fn show_in_folder(&self, place: &Path) -> Result<(), String>;
}

/// The start of a terminal with the PC's own shell, in the folder `folder`.
pub fn shell_in(folder: &Path) -> ProgramStart {
    let program: PathBuf = if cfg!(windows) {
        let on_path = |name: &str| std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|folder| folder.join(name).exists()));
        if on_path("pwsh.exe") { "pwsh.exe" } else { "powershell.exe" }.into()
    } else {
        std::env::var_os("SHELL").filter(|shell| !shell.is_empty()).map_or_else(|| "sh".into(), PathBuf::from)
    };
    // The person types `claude` there too: their plan pays, as for a session.
    ProgramStart { program, args: Vec::new(), folder: crate::claude_code::as_on_disk(folder), left_out: left_out_of(own_variables()) }
}

/// Runs `git` with `args` in `folder`, and waits for its end. It asks for no
/// password: nobody would see the question.
///
/// Returns the last line it said when it failed.
fn git(folder: &Path, args: &[&str]) -> Result<(), String> {
    let git: PathBuf = needed::find_git().ok_or("Storvald needs Git.")?;
    let mut command: std::process::Command = std::process::Command::new(git);
    command.args(args).current_dir(folder).env("GIT_TERMINAL_PROMPT", "0").stdin(std::process::Stdio::null());
    without_window(&mut command);
    let output: std::process::Output = command.output().map_err(|why| format!("Git didn't start: {why}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said: String = String::from_utf8_lossy(&output.stderr).into_owned();
    Err(said.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("Git failed.").trim_start_matches("fatal: ").to_string())
}

/// The programs of this PC.
#[derive(Default)]
pub struct OsPrograms {
    /// Where `claude` is, once it was found.
    claude: OnceLock<PathBuf>,
    /// What each session runs in, by its program's id and start: the programs
    /// of the PC are looked through once for each.
    runs_in: Mutex<HashMap<(u32, u64), RunsIn>>,
    /// The id of the keeper, which starts Storvald's programs in its place
    /// (`keeper`): one it started runs in Storvald too.
    keeper: Mutex<Option<u32>>,
}

impl OsPrograms {
    /// The programs started by the process `pid` run in Storvald too.
    pub fn count_in_storvald(&self, pid: u32) {
        *self.keeper.lock().unwrap_or_else(PoisonError::into_inner) = Some(pid);
    }

    /// The ids of the processes whose programs run in Storvald: this one, and
    /// its keeper.
    fn storvalds(&self) -> [u32; 2] {
        [std::process::id(), self.keeper.lock().unwrap_or_else(PoisonError::into_inner).unwrap_or(std::process::id())]
    }
}

impl Programs for OsPrograms {
    /// Looks again at each call until it is there: the person may install it
    /// while Storvald runs.
    fn claude(&self) -> Option<PathBuf> {
        if let Some(found) = self.claude.get() {
            return Some(found.clone());
        }
        let found: PathBuf = find_claude()?;
        Some(self.claude.get_or_init(|| found).clone())
    }

    fn rinko(&self, places: RinkoPlaces<'_>) -> Option<PathBuf> {
        find_rinko(places)
    }

    fn has(&self, needed: Needed) -> bool {
        match needed {
            Needed::Git => needed::find_git().is_some(),
            Needed::ClaudeCode => self.claude().is_some(),
            Needed::Rust | Needed::RustForStorvald => own_build::find_cargo().is_some(),
        }
    }

    fn follow_path_of_pc(&self) {
        needed::follow_path_of_pc();
    }

    fn make_repository(&self, folder: &Path) -> Result<(), String> {
        git(folder, &["init", "--quiet"])
    }

    /// Of a repository of any size, the names of its files and what is in that
    /// folder alone come over the network.
    fn fetch_folder(&self, repository: &str, folder: &str, into: &Path) -> Result<(), String> {
        std::fs::create_dir_all(into).map_err(|why| format!("{}: {why}", into.display()))?;
        git(into, &["clone", "--quiet", "--depth", "1", "--filter=blob:none", "--sparse", repository, "."])?;
        git(into, &["sparse-checkout", "set", "--no-cone", &format!("/{folder}/")])?;
        if into.join(folder).is_dir() { Ok(()) } else { Err(format!("{repository} has no {folder}")) }
    }

    fn sessions(&self) -> Result<Vec<LiveSession>, String> {
        let claude: PathBuf = self.claude().ok_or("claude is not installed")?;
        let start: ProgramStart = ProgramStart { program: claude, args: vec!["agents".to_string(), "--json".to_string()], folder: std::env::temp_dir(), left_out: left_out_of(own_variables()) };
        let mut command: std::process::Command = start.command();
        command.stdin(std::process::Stdio::null());
        without_window(&mut command);
        let output: std::process::Output = command.output().map_err(|e| format!("{}: {e}", start.program.display()))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        let mut sessions: Vec<LiveSession> = parse_sessions(&String::from_utf8_lossy(&output.stdout))?;
        let mut known = self.runs_in.lock().unwrap_or_else(PoisonError::into_inner);
        let mut running: Option<RunningPrograms> = None;
        let storvalds: [u32; 2] = self.storvalds();
        for session in &mut sessions {
            session.runs_in = known.entry((session.pid, session.started_ms)).or_insert_with(|| running.get_or_insert_with(RunningPrograms::now).runs_in(session.pid, storvalds)).clone();
        }
        Ok(sessions)
    }

    fn start_on_console(&self, _key: &str, start: &ProgramStart, size: ConsoleSize, hear: HearConsole) -> Result<Box<dyn Console>, String> {
        OsConsole::start(start, size, hear).map(|console| Box::new(console) as Box<dyn Console>).map_err(|why| format!("{}: {why}", start.program.display()))
    }

    fn programs_over(&self, pid: u32) -> Vec<u32> {
        RunningPrograms::now().over(pid).map(|(above, _)| above).collect()
    }

    fn has_started_any(&self, pid: u32) -> bool {
        RunningPrograms::now().has_started_any(pid, started_at)
    }

    fn show_window(&self, pid: u32, folder: &Path) -> bool {
        show_window_of(pid, None) || RunningPrograms::now().editor_of(pid, self.storvalds()).is_some_and(|(editor, _)| show_window_of(editor, folder.file_name().map(|name| name.to_string_lossy()).as_deref()))
    }

    fn start_piped(&self, _key: &str, start: ProgramStart, mut hear: HearProgram) -> Sender<String> {
        let (to_program, lines): (Sender<String>, Receiver<String>) = mpsc::channel();
        // An error: the OS has no thread to give. What is said then goes
        // nowhere, as to a program that has ended.
        let _ = std::thread::Builder::new().name("storvald-claude".to_string()).spawn(move || {
            let why: String = run_piped(&start, lines, &mut hear).unwrap_or_else(|why| format!("{}: {why}", start.program.display()));
            hear(FromProgram::Ended(why));
        });
        to_program
    }

    fn has_bin(&self, place: &Path) -> bool {
        recycle_bin::keeps(place)
    }

    fn put_in_bin(&self, place: &Path) -> Result<(), String> {
        recycle_bin::put(place).map_err(|why| match why {
            NotPut::SaidNo => String::new(),
            NotPut::Refused(why) => cannot(format!("delete `{}`", name_at(place)), why),
        })
    }

    fn delete_for_good(&self, place: &Path) -> Result<(), String> {
        crate::file_names::delete_for_good(place)
    }

    fn show_in_folder(&self, place: &Path) -> Result<(), String> {
        crate::show_in_folder::show(place)
    }
}

/// The programs that run on the PC: each with the one that started it and its
/// file's name.
struct RunningPrograms(HashMap<u32, (u32, String)>);

impl RunningPrograms {
    fn now() -> RunningPrograms {
        RunningPrograms(running_programs())
    }

    /// The programs over `pid`: the one that started it, the one that started
    /// that, and so on, each with its file's name.
    ///
    /// Gotcha: the OS gives the id of a program that has ended to another, so
    /// a chain can come back to itself.
    fn over(&self, pid: u32) -> impl Iterator<Item = (u32, &str)> {
        /// More than any session is deep.
        const MOST: usize = 16;
        let above = |pid: u32| self.0.get(&pid).and_then(|(parent, _)| Some((*parent, self.0.get(parent)?.1.as_str())));
        std::iter::successors(above(pid), move |(pid, _)| above(*pid)).take(MOST)
    }

    /// The editor `pid` runs in, its topmost program, and what it is called.
    /// `None`: it runs in Storvald (one of `storvalds`), or in no editor.
    ///
    /// The topmost: VS Code starts a session from a program of its own that
    /// has no window.
    fn editor_of(&self, pid: u32, storvalds: [u32; 2]) -> Option<(u32, &'static str)> {
        self.over(pid).take_while(|(above, _)| !storvalds.contains(above)).filter_map(|(above, file)| Some((above, editor_named(file)?))).last()
    }

    /// Whether a program `pid` started still runs. Windows' own helper of a
    /// console counts for none.
    ///
    /// `started_at`: when a program started, `None` when the OS does not say.
    /// Needed because Windows gives the id of a program that has ended to
    /// another, while those it started keep that id as their parent's: a
    /// program older than `pid` is none it started.
    ///
    /// Gotcha: one whose start Windows does not say (another account's, one
    /// run as administrator) counts for none.
    fn has_started_any(&self, pid: u32, started_at: impl Fn(u32) -> Option<StartedAt>) -> bool {
        self.0
            .iter()
            .filter(|(_, (parent, file))| *parent == pid && !matches!(file.to_lowercase().as_str(), "conhost.exe" | "openconsole.exe"))
            .any(|(child, _)| started_at(*child).zip(started_at(pid)).is_some_and(|(child, parent)| child >= parent))
    }

    /// What `pid` runs in: Storvald when one of `storvalds`, the window and
    /// its keeper, is over it.
    fn runs_in(&self, pid: u32, storvalds: [u32; 2]) -> RunsIn {
        if self.over(pid).any(|(above, _)| storvalds.contains(&above)) {
            RunsIn::Storvald
        } else {
            self.editor_of(pid, storvalds).map_or(RunsIn::Terminal, |(_, name)| RunsIn::Editor(name.to_string()))
        }
    }
}

/// When a program started, to compare with another's: the greater, the later.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct StartedAt(u64);

/// When the program with the id `pid` started. `None` when Windows does not
/// say: it has ended, or is another account's.
#[cfg(windows)]
fn started_at(pid: u32) -> Option<StartedAt> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let nothing: FILETIME = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut start, mut end, mut in_kernel, mut in_program): (FILETIME, FILETIME, FILETIME, FILETIME) = (nothing, nothing, nothing, nothing);
    // SAFETY: the handle is this function's own, not zero where it is used,
    // and closed at once. The four times are written during the call alone.
    let is_told: bool = unsafe {
        let program = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if program == 0 {
            return None;
        }
        let is_told: bool = GetProcessTimes(program, &raw mut start, &raw mut end, &raw mut in_kernel, &raw mut in_program) != 0;
        CloseHandle(program);
        is_told
    };
    is_told.then_some(StartedAt(u64::from(start.dwHighDateTime) << 32 | u64::from(start.dwLowDateTime)))
}

/// The same for every program: here one whose parent has ended is given
/// another parent, so no id stands for a program that is gone.
#[cfg(not(windows))]
fn started_at(_pid: u32) -> Option<StartedAt> {
    Some(StartedAt(0))
}

/// Every program that runs, by its id: the id of the one that started it, and
/// its file's name. Empty when the OS does not say.
#[cfg(windows)]
fn running_programs() -> HashMap<u32, (u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let mut programs: HashMap<u32, (u32, String)> = HashMap::new();
    // SAFETY: the snapshot is a handle of this function's own, closed at its
    // end. `entry` is a plain block of numbers and letters that says its own
    // size, as Windows asks, and is written during the calls alone.
    unsafe {
        let snapshot: HANDLE = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return programs;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut is_there: bool = Process32FirstW(snapshot, &raw mut entry) != 0;
        while is_there {
            let length: usize = entry.szExeFile.iter().position(|letter| *letter == 0).unwrap_or(entry.szExeFile.len());
            programs.insert(entry.th32ProcessID, (entry.th32ParentProcessID, String::from_utf16_lossy(&entry.szExeFile[..length])));
            is_there = Process32NextW(snapshot, &raw mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    programs
}

#[cfg(not(windows))]
fn running_programs() -> HashMap<u32, (u32, String)> {
    let Ok(output) = std::process::Command::new("ps").args(["-A", "-o", "pid=,ppid=,comm="]).output() else { return HashMap::new() };
    programs_in(&String::from_utf8_lossy(&output.stdout))
}

/// Reads what `ps -A -o pid=,ppid=,comm=` prints: a program a line.
#[cfg(any(test, not(windows)))]
fn programs_in(lines: &str) -> HashMap<u32, (u32, String)> {
    let program = |line: &str| {
        let (pid, rest): (&str, &str) = line.trim_start().split_once(' ')?;
        let (parent, file): (&str, &str) = rest.trim_start().split_once(' ')?;
        Some((pid.parse().ok()?, (parent.parse().ok()?, file.trim().rsplit('/').next().unwrap_or_default().to_string())))
    };
    lines.lines().filter_map(program).collect()
}

/// The variables that tell a program what its terminal can do: every color,
/// and letters as xterm takes them. The last has Claude Code draw a whole
/// screen anew: Windows' console leaves bits of the old one else.
const OF_A_TERMINAL: [(&str, &str); 3] = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor"), ("CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT", "1")];

/// Whether the variable `name` speaks of the terminal Storvald itself was
/// started from, which is not the one the program gets.
fn is_of_another_terminal(name: &str) -> bool {
    ["WT_", "VSCODE_", "TERM_PROGRAM"].iter().any(|start| name.starts_with(start))
}

/// How much is read at once of what a program on a console writes.
const READ_BYTES: usize = 64 * 1024;

/// What the thread of a console carries out.
enum ToConsole {
    Write(Vec<u8>),
    Resize(ConsoleSize),
    Close,
}

/// A console of this PC (Windows' ConPTY, a pseudo-terminal elsewhere).
///
/// Needed with a thread that has the console to itself: a program that reads
/// nothing holds up the one that writes to it, and closing waits for the
/// program's end.
struct OsConsole {
    pid: u32,
    to_thread: Sender<ToConsole>,
}

impl OsConsole {
    /// Starts `start` on a console `size` large.
    ///
    /// Returns why it did not start.
    fn start(start: &ProgramStart, size: ConsoleSize, mut hear: HearConsole) -> Result<OsConsole, String> {
        use portable_pty::{CommandBuilder, PtySize, native_pty_system};
        let in_letters = |size: ConsoleSize| PtySize { rows: size.lines, cols: size.columns, pixel_width: 0, pixel_height: 0 };
        let mut command: CommandBuilder = CommandBuilder::new(&start.program);
        command.args(&start.args);
        command.cwd(&start.folder);
        start.left_out.iter().cloned().chain(own_variables().filter(|name| is_of_another_terminal(name))).for_each(|name| command.env_remove(name));
        OF_A_TERMINAL.iter().for_each(|(name, value)| command.env(name, value));

        let pair = native_pty_system().openpty(in_letters(size)).map_err(|e| e.to_string())?;
        let mut child = pair.slave.spawn_command(command).map_err(|e| e.to_string())?;
        // Its own end alone is open now: what reads the console hears its end.
        drop(pair.slave);
        #[cfg(windows)]
        if let Some(handle) = child.as_raw_handle() {
            end_with_storvald(handle);
        }
        let pid: u32 = child.process_id().ok_or("it has ended already")?;
        let mut killer = child.clone_killer();
        let mut output = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let mut input = pair.master.take_writer().map_err(|e| e.to_string())?;
        let console = pair.master;
        let (to_thread, asks): (Sender<ToConsole>, Receiver<ToConsole>) = mpsc::channel();
        let (to_reader, status) = mpsc::channel();
        let thread = |name: &str| std::thread::Builder::new().name(format!("storvald-console-{name}"));

        thread("in").spawn(move || {
            for ask in asks {
                match ask {
                    // An error: the program has ended, which its reader hears.
                    ToConsole::Write(bytes) => drop(input.write_all(&bytes).and_then(|()| input.flush())),
                    ToConsole::Resize(size) => drop(console.resize(in_letters(size))),
                    ToConsole::Close => break,
                }
            }
            // The programs hear that their console closes, and end; one that
            // does not is ended.
            drop(input);
            drop(console);
            let _ = killer.kill();
        }).map_err(|e| e.to_string())?;
        // On Windows a console stays open when its program has ended.
        let when_ended: Sender<ToConsole> = to_thread.clone();
        thread("wait").spawn(move || {
            let why: String = match child.wait() {
                Ok(status) if status.success() => String::new(),
                Ok(status) => status.to_string(),
                Err(why) => why.to_string(),
            };
            let _ = to_reader.send(why);
            let _ = when_ended.send(ToConsole::Close);
        }).map_err(|e| e.to_string())?;
        thread("out").spawn(move || {
            let mut bytes: Vec<u8> = vec![0; READ_BYTES];
            loop {
                match output.read(&mut bytes) {
                    Ok(0) => break,
                    Ok(length) => hear(FromConsole::Wrote(bytes[..length].to_vec())),
                    Err(why) if why.kind() == std::io::ErrorKind::Interrupted => {}
                    // A Mac and Linux say the end so.
                    Err(_) => break,
                }
            }
            hear(FromConsole::Ended(status.recv().unwrap_or_default()));
        }).map_err(|e| e.to_string())?;
        Ok(OsConsole { pid, to_thread })
    }

    fn ask(&self, ask: ToConsole) {
        // An error: the console is closed.
        let _ = self.to_thread.send(ask);
    }
}

impl Console for OsConsole {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn write(&self, bytes: Vec<u8>) {
        self.ask(ToConsole::Write(bytes));
    }

    fn resize(&self, size: ConsoleSize) {
        self.ask(ToConsole::Resize(size));
    }

    fn shows_itself_again(&self) -> bool {
        cfg!(windows)
    }
}

impl Drop for OsConsole {
    fn drop(&mut self) {
        self.ask(ToConsole::Close);
    }
}

/// How much of what a program said of its own troubles is kept.
const TROUBLE_LETTERS: usize = 2_000;

/// Runs `start` until it ends: hands it `lines`, and `hear` the lines it
/// writes.
///
/// Returns why it ended, "" for a plain end; an error when it did not start.
fn run_piped(start: &ProgramStart, lines: Receiver<String>, hear: &mut HearProgram) -> std::io::Result<String> {
    let mut command: std::process::Command = start.command();
    let pipe = std::process::Stdio::piped;
    command.stdin(pipe()).stdout(pipe()).stderr(pipe());
    without_window(&mut command);
    let mut child: std::process::Child = command.spawn()?;
    #[cfg(windows)]
    end_with_storvald(std::os::windows::io::AsRawHandle::as_raw_handle(&child));
    let no_pipe = || std::io::Error::other("it has no input or output");
    let mut input: std::process::ChildStdin = child.stdin.take().ok_or_else(no_pipe)?;
    let output: std::process::ChildStdout = child.stdout.take().ok_or_else(no_pipe)?;
    let mut errors: std::process::ChildStderr = child.stderr.take().ok_or_else(no_pipe)?;
    // Ends when the page lets go of the other end, or the program takes no
    // more. Its end closes the program's input.
    std::thread::Builder::new().name("storvald-to-claude".to_string()).spawn(move || {
        for line in lines {
            if input.write_all(format!("{line}\n").as_bytes()).and_then(|()| input.flush()).is_err() {
                break;
            }
        }
    })?;
    // Read while the program runs: one that nobody reads stops once its pipe
    // is full.
    let trouble: std::thread::JoinHandle<String> = std::thread::Builder::new().name("storvald-claude-errors".to_string()).spawn(move || {
        let mut bytes: Vec<u8> = Vec::new();
        let _ = errors.read_to_end(&mut bytes);
        let text: String = String::from_utf8_lossy(&bytes).trim().to_string();
        let letters: usize = text.chars().count();
        text.chars().skip(letters.saturating_sub(TROUBLE_LETTERS)).collect()
    })?;
    let mut output = std::io::BufReader::new(output);
    let mut bytes: Vec<u8> = Vec::new();
    while output.read_until(b'\n', &mut bytes)? > 0 {
        let line: String = String::from_utf8_lossy(&bytes).trim_end().to_string();
        bytes.clear();
        if !line.is_empty() {
            hear(FromProgram::Line(line));
        }
    }
    let status: std::process::ExitStatus = child.wait()?;
    let trouble: String = trouble.join().unwrap_or_default();
    Ok(match (status.success(), trouble.is_empty()) {
        (true, _) => String::new(),
        (false, true) => status.to_string(),
        (false, false) => trouble,
    })
}

/// Has Windows end the program with the handle `child`, and every program it
/// starts, when Storvald ends.
///
/// Needed because Windows lets a program live on when the one that started it
/// is gone: after a crash of Storvald, a `claude` at work would go on with
/// nobody to see it.
///
/// Gotcha: an OS that refuses says nothing here: the program then ends as it
/// does elsewhere, when its input closes.
#[cfg(windows)]
fn end_with_storvald(child: std::os::windows::io::RawHandle) {
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject};
    /// The one job of all of them. Its handle stays open for as long as
    /// Storvald runs; Windows closes it with the process, and so ends them.
    static JOB: OnceLock<HANDLE> = OnceLock::new();
    let job: HANDLE = *JOB.get_or_init(|| {
        // SAFETY: no name and no rights of its own are asked for. The limits
        // are a plain block of numbers, zero but for one flag, read during
        // the call.
        unsafe {
            let job: HANDLE = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32);
            job
        }
    });
    // SAFETY: `child` is a process Storvald started and still holds.
    unsafe { AssignProcessToJobObject(job, child as HANDLE) };
}

/// Has a console program started by `command` open no window: one would
/// blink on the screen at each look at the sessions.
#[cfg(windows)]
pub(crate) fn without_window(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    /// Windows' own name and number for it.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn without_window(_command: &mut std::process::Command) {}

/// Brings the window of the program `pid` to the front, out of the task bar
/// when it is down there. Of several, the one in front of the others, and
/// before it one whose title has `word`.
///
/// Returns false when no window is its.
#[cfg(windows)]
fn show_window_of(pid: u32, word: Option<&str>) -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GA_ROOTOWNER, GetAncestor, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindow};

    struct Search<'a> {
        pid: u32,
        word: Option<&'a str>,
        found: HWND,
    }

    /// Windows says that a console's window is the program's that runs in
    /// it. Windows Terminal draws the console itself: the program has an
    /// unseen window then, and the terminal's is the one that owns it.
    unsafe extern "system" fn look_at(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `EnumWindows` below hands on the address of its `search`,
        // which lives until that call returns.
        let search: &mut Search<'_> = unsafe { &mut *(search as *mut Search<'_>) };
        let mut owner: u32 = 0;
        // SAFETY: `window` is one Windows just named, `owner` a local.
        unsafe { GetWindowThreadProcessId(window, &mut owner) };
        if owner != search.pid {
            return 1;
        }
        // SAFETY: both only read `window`, and say 0 of one that is gone.
        let shown: HWND = unsafe { GetAncestor(window, GA_ROOTOWNER) };
        if shown == 0 || unsafe { IsWindowVisible(shown) } == 0 {
            return 1;
        }
        let Some(word) = search.word else {
            search.found = shown;
            return 0;
        };
        let mut title: [u16; 512] = [0; 512];
        // SAFETY: Windows writes no more than the length it is told.
        let length: i32 = unsafe { GetWindowTextW(shown, title.as_mut_ptr(), title.len() as i32) };
        let title: String = String::from_utf16_lossy(&title[..usize::try_from(length).unwrap_or_default()]);
        if title.is_empty() {
            return 1;
        }
        let has_word: bool = title.contains(word);
        if has_word || search.found == 0 {
            search.found = shown;
        }
        BOOL::from(!has_word)
    }

    let mut search: Search<'_> = Search { pid, word, found: 0 };
    // SAFETY: `look_at` takes `search` back as what it is, and no call of it
    // outlives this one.
    unsafe { EnumWindows(Some(look_at), &raw mut search as LPARAM) };
    if search.found == 0 {
        return false;
    }
    // SAFETY: each takes any window, one that is gone too.
    unsafe {
        if IsIconic(search.found) != 0 {
            ShowWindow(search.found, SW_RESTORE);
        }
        SetForegroundWindow(search.found);
    }
    true
}

#[cfg(not(windows))]
fn show_window_of(_pid: u32, _word: Option<&str>) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a session of VS Code reads as a terminal's, one Storvald
    /// started as another program's, or a chain that ends in itself is
    /// followed for ever.
    #[test]
    fn a_session_runs_in_the_program_over_it() {
        let own: u32 = std::process::id();
        let storvalds: [u32; 2] = [own, 60];
        let running = RunningPrograms(programs_in(&format!("    1     0 /sbin/init\n   20     1 /opt/vscode/code\n   21    20 code\n   22    21 claude\n   30     1 zsh\n   31    30 claude\n{own}    20 storvald\n   41 {own} claude\n   51    52 a\n   52    51 b\n   60     1 storvald\n   61    60 claude\nnot a program\n")));
        assert_eq!(running.editor_of(22, storvalds), Some((20, "VS Code")), "its topmost program has the window");
        assert_eq!([22, 31, 41, 51, 99, 61].map(|pid| running.runs_in(pid, storvalds)), [RunsIn::Editor("VS Code".to_string()), RunsIn::Terminal, RunsIn::Storvald, RunsIn::Terminal, RunsIn::Terminal, RunsIn::Storvald]);
        assert_eq!(running.editor_of(41, storvalds), None, "Storvald itself was started in VS Code");
        let one_after_another = |pid: u32| Some(StartedAt(u64::from(pid)));
        assert!(running.has_started_any(30, one_after_another) && !running.has_started_any(31, one_after_another));
        let helper = RunningPrograms(HashMap::from([(8, (7, "conhost.exe".to_string()))]));
        assert!(!helper.has_started_any(7, one_after_another), "Windows' own helper is no work");
    }

    /// One folder of a repository comes, dot files and folders in it too, and
    /// nothing of the others; a repository that isn't there says so.
    ///
    /// Red when the steps `git` is asked for no longer fit together: a new
    /// project then gets no template.
    #[test]
    fn one_folder_of_a_repository_is_fetched() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_fetch_{}", std::process::id()));
        let _ = crate::file_names::delete_for_good(&folder);
        let from: PathBuf = folder.join("from");
        for file in ["templates/html/recipe.md", "templates/html/.storvald/run.txt", "templates/other/recipe.md", "src/main.rs"] {
            let file: PathBuf = from.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "text").unwrap();
        }
        for args in [&["init", "--quiet"][..], &["add", "."], &["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "Start"]] {
            git(&from, args).expect("git works");
        }
        let address = |of: &Path| format!("file:///{}", of.display().to_string().replace('\\', "/").trim_start_matches('/'));
        let into: PathBuf = folder.join("into");
        OsPrograms::default().fetch_folder(&address(&from), "templates/html", &into).expect("it is there");
        let is_there = |file: &str| into.join(file).is_file();
        assert!(is_there("templates/html/recipe.md") && is_there("templates/html/.storvald/run.txt"));
        assert!(!is_there("templates/other/recipe.md") && !is_there("src/main.rs"));
        let wrong = |repository: &str, of: &str, into: &str| OsPrograms::default().fetch_folder(repository, of, &folder.join(into)).expect_err("nothing is there");
        assert!(wrong(&address(&from), "templates/none", "a").contains("has no templates/none"));
        assert!(!wrong(&address(&folder.join("nowhere")), "templates/html", "b").is_empty());
        crate::file_names::delete_for_good(&folder).expect("Git's read-only files can be deleted too");
    }

    /// A shell with the id of a program that ended long ago has started none
    /// of what that program left behind.
    ///
    /// Red when a parent's id is all that is asked: a terminal at rest then
    /// says "A command is still running" as the window closes.
    #[test]
    fn a_program_older_than_the_shell_is_none_it_started() {
        let shell: u32 = 7;
        let running = RunningPrograms(HashMap::from([(shell, (1, "pwsh.exe".to_string())), (8, (shell, "left behind.exe".to_string()))]));
        let started = |left_behind: Option<u64>| running.has_started_any(shell, |pid| if pid == shell { Some(StartedAt(100)) } else { left_behind.map(StartedAt) });
        assert_eq!([Some(99), Some(100), Some(101), None].map(started), [false, true, true, false]);
    }

    /// The OS is asked: a program this one starts is younger than it.
    #[test]
    fn the_os_says_when_a_program_started() {
        let mut child = std::process::Command::new(if cfg!(windows) { "cmd.exe" } else { "cat" }).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().expect("it starts");
        assert!(started_at(child.id()).expect("the child") >= started_at(std::process::id()).expect("this one"));
        assert!(RunningPrograms::now().has_started_any(std::process::id(), started_at));
        drop(child.stdin.take());
        child.wait().expect("it ends");
    }

    /// The OS is asked: this test's own program is among those that run.
    #[test]
    fn the_programs_that_run_are_listed() {
        let running: HashMap<u32, (u32, String)> = running_programs();
        let (_, file): &(u32, String) = running.get(&std::process::id()).expect("this program runs");
        assert!(file.starts_with("storvald"), "{file}");
    }
}
