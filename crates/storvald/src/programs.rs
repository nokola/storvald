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

use crate::claude_code::{LiveSession, ProgramStart, RunsIn, editor_named, find_claude, left_out_of, own_variables, parse_sessions};

/// What a program started with `Programs::start_piped` said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromProgram {
    /// A line it wrote.
    Line(String),
    /// It has ended, or never started. Not empty: why, when that was no
    /// plain end.
    Ended(String),
}

/// What hears such a program, on a thread of its own.
pub type HearProgram = Box<dyn FnMut(FromProgram) + Send>;

/// What a page asks of the programs beside Storvald.
///
/// WARNING: `claude` and `sessions` read the disk and wait for a program:
/// call them on a thread, but for a person's press.
pub trait Programs: Send + Sync {
    /// Where the person's `claude` is. `None`: it is not installed.
    fn claude(&self) -> Option<PathBuf>;

    /// Every session of Claude Code that runs on this PC, the last one
    /// started first.
    ///
    /// Returns why there is no list.
    fn sessions(&self) -> Result<Vec<LiveSession>, String>;

    /// Starts `start` in a terminal window of its own. `when_ended` is
    /// called on another thread once the program has ended.
    ///
    /// Returns the program's id, or why it did not start.
    fn open_terminal(&self, start: &ProgramStart, when_ended: Box<dyn FnOnce() + Send>) -> Result<u32, String>;

    /// Brings the window the program with the id `pid` shows in to the
    /// front: its own, else the one of the editor it runs in. Of an editor's
    /// windows, the one with `folder` open.
    ///
    /// Returns false when there is none Storvald can find.
    fn show_window(&self, pid: u32, folder: &Path) -> bool;

    /// Starts `start` with no window, and calls `hear` with each line it
    /// writes and with its end. It ends with Storvald, however that ends.
    ///
    /// Returns at once what its lines go to it through: the program starts on
    /// a thread, which can take a tenth of a second. Dropped, the program
    /// hears that no more comes, and ends.
    fn start_piped(&self, start: ProgramStart, hear: HearProgram) -> Sender<String>;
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

/// The programs of this PC.
#[derive(Default)]
pub struct OsPrograms {
    /// Where `claude` is, once it was found.
    claude: OnceLock<PathBuf>,
    /// What each session runs in, by its program's id and start: the programs
    /// of the PC are looked through once for each.
    runs_in: Mutex<HashMap<(u32, u64), RunsIn>>,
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
        for session in &mut sessions {
            session.runs_in = known.entry((session.pid, session.started_ms)).or_insert_with(|| running.get_or_insert_with(RunningPrograms::now).runs_in(session.pid)).clone();
        }
        Ok(sessions)
    }

    fn open_terminal(&self, start: &ProgramStart, when_ended: Box<dyn FnOnce() + Send>) -> Result<u32, String> {
        let mut command: std::process::Command = in_terminal(start)?;
        let mut child: std::process::Child = spawn_with_own_console(&mut command).map_err(|e| format!("{}: {e}", start.program.display()))?;
        let pid: u32 = child.id();
        // An error: the OS has no thread to give. The terminal's row then
        // stays until Storvald ends.
        let _ = std::thread::Builder::new().name("storvald-terminal".to_string()).spawn(move || {
            let _ = child.wait();
            when_ended();
        });
        Ok(pid)
    }

    fn show_window(&self, pid: u32, folder: &Path) -> bool {
        show_window_of(pid, None) || RunningPrograms::now().editor_of(pid).is_some_and(|(editor, _)| show_window_of(editor, folder.file_name().map(|name| name.to_string_lossy()).as_deref()))
    }

    fn start_piped(&self, start: ProgramStart, mut hear: HearProgram) -> Sender<String> {
        let (to_program, lines): (Sender<String>, Receiver<String>) = mpsc::channel();
        // An error: the OS has no thread to give. What is said then goes
        // nowhere, as to a program that has ended.
        let _ = std::thread::Builder::new().name("storvald-claude".to_string()).spawn(move || {
            let why: String = run_piped(&start, lines, &mut hear).unwrap_or_else(|why| format!("{}: {why}", start.program.display()));
            hear(FromProgram::Ended(why));
        });
        to_program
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
    /// `None`: it runs in Storvald, or in no editor.
    ///
    /// The topmost: VS Code starts a session from a program of its own that
    /// has no window.
    fn editor_of(&self, pid: u32) -> Option<(u32, &'static str)> {
        self.over(pid).take_while(|(above, _)| *above != std::process::id()).filter_map(|(above, file)| Some((above, editor_named(file)?))).last()
    }

    fn runs_in(&self, pid: u32) -> RunsIn {
        if self.over(pid).any(|(above, _)| above == std::process::id()) {
            RunsIn::Storvald
        } else {
            self.editor_of(pid).map_or(RunsIn::Terminal, |(_, name)| RunsIn::Editor(name.to_string()))
        }
    }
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
    end_with_storvald(&child);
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

/// Has Windows end `child`, and every program it starts, when Storvald ends.
///
/// Needed because Windows lets a program live on when the one that started it
/// is gone: after a crash of Storvald, a `claude` at work would go on with
/// nobody to see it.
///
/// Gotcha: an OS that refuses says nothing here: the program then ends as it
/// does elsewhere, when its input closes.
#[cfg(windows)]
fn end_with_storvald(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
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
    unsafe { AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) };
}

#[cfg(not(windows))]
fn end_with_storvald(_child: &std::process::Child) {}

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

/// The command that shows `start` in a terminal window of its own.
#[cfg(windows)]
fn in_terminal(start: &ProgramStart) -> Result<std::process::Command, String> {
    use std::os::windows::process::CommandExt;
    /// Windows' own name and number for it: the window is a console's, or a
    /// tab of Windows Terminal where that is the person's terminal.
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    let mut command: std::process::Command = start.command();
    command.creation_flags(CREATE_NEW_CONSOLE);
    Ok(command)
}

/// Starts `command` with the keyboard and the screen of its own console.
///
/// Needed for a Storvald that was itself started from a terminal: a program
/// it starts gets that terminal's input and output by default, so `claude`
/// would draw into the old window and leave its own empty.
#[cfg(windows)]
fn spawn_with_own_console(command: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle};
    const EACH: [STD_HANDLE; 3] = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
    /// One start at a time: the second would put back what the first took
    /// away.
    static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one: std::sync::MutexGuard<'_, ()> = STARTING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // SAFETY: these calls read and write three numbers of this process. The
    // handles stay open, and go back where they were right after the start.
    let own = EACH.map(|which| unsafe { GetStdHandle(which) });
    for which in EACH {
        unsafe { SetStdHandle(which, 0) };
    }
    let child: std::io::Result<std::process::Child> = command.spawn();
    for (which, handle) in EACH.into_iter().zip(own) {
        unsafe { SetStdHandle(which, handle) };
    }
    child
}

#[cfg(not(windows))]
fn spawn_with_own_console(command: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    command.spawn()
}

#[cfg(not(windows))]
fn in_terminal(start: &ProgramStart) -> Result<std::process::Command, String> {
    if cfg!(target_os = "macos") {
        return Err("Storvald opens no terminal on a Mac yet".to_string());
    }
    // Debian's name for the person's own terminal; `-e` and what follows is
    // the program it shows.
    let mut whole: ProgramStart = start.clone();
    whole.args = ["-e".to_string(), start.program.display().to_string()].into_iter().chain(start.args.iter().cloned()).collect();
    whole.program = PathBuf::from("x-terminal-emulator");
    Ok(whole.command())
}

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
        let running = RunningPrograms(programs_in(&format!("    1     0 /sbin/init\n   20     1 /opt/vscode/code\n   21    20 code\n   22    21 claude\n   30     1 zsh\n   31    30 claude\n{own}    20 storvald\n   41 {own} claude\n   51    52 a\n   52    51 b\nnot a program\n")));
        assert_eq!(running.editor_of(22), Some((20, "VS Code")), "its topmost program has the window");
        assert_eq!([22, 31, 41, 51, 99].map(|pid| running.runs_in(pid)), [RunsIn::Editor("VS Code".to_string()), RunsIn::Terminal, RunsIn::Storvald, RunsIn::Terminal, RunsIn::Terminal]);
        assert_eq!(running.editor_of(41), None, "Storvald itself was started in VS Code");
    }

    /// The OS is asked: this test's own program is among those that run.
    #[test]
    fn the_programs_that_run_are_listed() {
        let running: HashMap<u32, (u32, String)> = running_programs();
        let (_, file): &(u32, String) = running.get(&std::process::id()).expect("this program runs");
        assert!(file.starts_with("storvald"), "{file}");
    }
}
