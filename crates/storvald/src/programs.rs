//! The programs Storvald works with beside its own window: `claude`, and
//! terminals.
//!
//! Needed behind one trait (`Programs`) so a page starts none itself: a test
//! says which sessions run and sees what was started, with no window on the
//! screen and no use of the person's plan.

use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender};

use crate::claude_code::{LiveSession, ProgramStart, find_claude, left_out_of, own_variables, parse_sessions};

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
    /// front.
    ///
    /// Returns false when it has none: it runs in another program, as a
    /// session of an editor does.
    fn show_window(&self, pid: u32) -> bool;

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
        parse_sessions(&String::from_utf8_lossy(&output.stdout))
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

    fn show_window(&self, pid: u32) -> bool {
        show_window_of(pid)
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

/// Brings the window of the console program `pid` to the front, out of the
/// task bar when it is down there.
///
/// Returns false when no window is its.
#[cfg(windows)]
fn show_window_of(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GA_ROOTOWNER, GetAncestor, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindow};

    struct Search {
        pid: u32,
        found: HWND,
    }

    /// Windows says that a console's window is the program's that runs in
    /// it. Windows Terminal draws the console itself: the program has an
    /// unseen window then, and the terminal's is the one that owns it.
    unsafe extern "system" fn look_at(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `EnumWindows` below hands on the address of its `search`,
        // which lives until that call returns.
        let search: &mut Search = unsafe { &mut *(search as *mut Search) };
        let mut owner: u32 = 0;
        // SAFETY: `window` is one Windows just named, `owner` a local.
        unsafe { GetWindowThreadProcessId(window, &mut owner) };
        if owner != search.pid {
            return 1;
        }
        // SAFETY: both only read `window`, and say 0 of one that is gone.
        let shown: HWND = unsafe { GetAncestor(window, GA_ROOTOWNER) };
        if shown != 0 && unsafe { IsWindowVisible(shown) } != 0 {
            search.found = shown;
            return 0;
        }
        1
    }

    let mut search: Search = Search { pid, found: 0 };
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
fn show_window_of(_pid: u32) -> bool {
    false
}
