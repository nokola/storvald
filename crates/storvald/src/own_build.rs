//! Storvald builds itself (docs/todo-updates.md/UP5): with "Local build"
//! picked in Settings and its own sources open as a project, a change to them
//! is built on a thread, and the program that comes of it waits beside the
//! running one (`update`) until the person presses Update.
//!
//! It leaves the PC to other work (UP17, UP21). While Claude is at work in the
//! sources a build waits, and one that started by itself ends; one of page
//! files alone, which the window shows as they are saved, never starts; and
//! with "Auto-build" off in the title bar nothing is built but at a press on
//! Build.
//!
//! The build is cargo's, with a profile of its own (`PROFILE`): about as fast
//! as a debug build, for a program as fast as a release one. Its folder in
//! `target` is its own too, so it never waits for a build in a terminal, nor
//! one of them for it. It runs at a low priority: Claude's own builds and the
//! window come first.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use crate::claude_code::{ProgramStart, is_in_project, left_out_of, own_variables};
use crate::needed::{program_on_pc, with_new_folders};
use crate::programs::Programs;
use turbodot::Waker;
use crate::update::OwnProgram;

/// The cargo profile Storvald builds itself with (the workspace's
/// `Cargo.toml`).
pub const PROFILE: &str = "release-incremental";

/// How long the sources stay as they are before a build starts: a person
/// who saves three files in a row gets one build.
const QUIET: Duration = Duration::from_secs(2);

/// How long they stay so while Claude is at work in another project of this
/// PC.
///
/// Needed because Claude may change these sources from there, some files at a
/// time with its own thinking and tests between them: a build after each
/// would run beside those tests, and often of half a change.
const QUIET_WITH_CLAUDE: Duration = Duration::from_secs(30);

/// How long the thread rests between two looks whether Claude is still at
/// work. Each starts a program (`Programs::sessions`).
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// `QUIET` and `LOOK_EVERY`, or what a test has in their place
/// (`OwnProgram::waits`).
#[derive(Clone, Copy, Debug)]
pub struct BuildWaits {
    pub quiet: Duration,
    pub look_every: Duration,
}

impl Default for BuildWaits {
    fn default() -> BuildWaits {
        BuildWaits { quiet: QUIET, look_every: LOOK_EVERY }
    }
}

/// How often a running build is asked whether it ended, or is to end.
const BUILD_STEP: Duration = Duration::from_millis(50);

/// How many lines of a failed build's errors are kept.
const ERROR_LINES: usize = 20;

/// Where Storvald's page files are in its sources (`OwnBuild::page_files`).
pub const PAGE_FILES: &str = "crates/storvald/ui";

/// Where gogo's own sources are in Storvald's: the compiler that reads a page
/// file (`BuildLook::is_gogo_changed`).
const GOGO_SOURCES: &str = "crates/gogo-ui";

/// Whether `path` is a file of gogo's own sources, in Storvald's sources in
/// `folder`.
fn is_gogo_source(folder: &Path, path: &Path) -> bool {
    path.strip_prefix(folder).is_ok_and(|inside| inside.starts_with(GOGO_SOURCES))
}

/// Whether `folder` holds Storvald's own sources: the manifest of its crate.
///
/// WARNING: reads a file: call it once, not at each frame.
pub fn is_storvalds_sources(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join("crates").join("storvald").join("Cargo.toml")).is_ok_and(|text| text.lines().any(|line| line.trim() == r#"name = "storvald""#))
}

/// What a build of Storvald gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The program's file.
    pub program: PathBuf,
    /// Every file it was built from, the crates of others' among them.
    pub sources: Vec<PathBuf>,
}

/// One cargo build of the `storvald` program from the sources in a folder.
pub struct CargoBuild {
    folder: PathBuf,
}

impl CargoBuild {
    pub fn of(folder: &Path) -> CargoBuild {
        CargoBuild { folder: folder.to_path_buf() }
    }

    /// The folder in `target` the build writes into.
    fn out(&self) -> PathBuf {
        self.folder.join("target").join(PROFILE)
    }

    /// The program the build writes.
    pub fn program(&self) -> PathBuf {
        self.out().join(if cfg!(windows) { "storvald.exe" } else { "storvald" })
    }

    /// The file in which cargo lists what the program was built from.
    pub fn dep_info(&self) -> PathBuf {
        self.out().join("storvald.d")
    }

    /// The words of the build, for a terminal too: `cargo` and what follows.
    pub fn args() -> Vec<String> {
        ["build", "--profile", PROFILE, "-p", "storvald", "--target-dir", "target"].map(str::to_string).to_vec()
    }

    /// Builds the program and waits for the build, or ends it once
    /// `is_stopped` says so.
    ///
    /// Returns it and what it was built from; or the build's errors.
    pub fn run(&self, is_stopped: &dyn Fn() -> bool) -> Result<Built, String> {
        let mut command: std::process::Command = std::process::Command::new(cargo());
        command.args(CargoBuild::args()).args(["--color", "never", "--message-format", "short"]).current_dir(&self.folder);
        command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
        at_low_priority(&mut command);
        let mut cargo: Child = command.spawn().map_err(|e| format!("cargo: {e}"))?;
        // Read on a thread of its own: a pipe nobody empties fills up, and
        // cargo waits for room in it.
        let said: Option<std::thread::JoinHandle<Vec<u8>>> = cargo.stderr.take().map(|mut errors| {
            std::thread::spawn(move || {
                let mut said: Vec<u8> = Vec::new();
                let _ = errors.read_to_end(&mut said);
                said
            })
        });
        let status: std::process::ExitStatus = loop {
            if let Some(status) = cargo.try_wait().map_err(|e| format!("cargo: {e}"))? {
                break status;
            }
            if is_stopped() {
                end(&mut cargo);
                return Err("the build was stopped".to_string());
            }
            std::thread::sleep(BUILD_STEP);
        };
        if !status.success() {
            let said: Vec<u8> = said.and_then(|said| said.join().ok()).unwrap_or_default();
            return Err(errors_in(&String::from_utf8_lossy(&said)));
        }
        Ok(Built { program: self.program(), sources: self.sources().unwrap_or_default() })
    }

    /// The files the last build was made from, the crates of others' among
    /// them. `None`: the sources were never built.
    pub fn sources(&self) -> Option<Vec<PathBuf>> {
        std::fs::read_to_string(self.dep_info()).ok().map(|listed| sources_in(&listed))
    }
}

/// The start of the same build in a terminal of the project in `folder`.
pub fn start_in_terminal(folder: &Path) -> ProgramStart {
    ProgramStart { program: cargo(), args: CargoBuild::args(), folder: folder.to_path_buf(), left_out: left_out_of(own_variables()) }
}

/// The `cargo` to build with. With none on the PC its name: the start then says
/// what is missing.
fn cargo() -> PathBuf {
    find_cargo().unwrap_or_else(|| PathBuf::from("cargo"))
}

/// The `cargo` on this PC: the one that started Storvald, else the one on the
/// `PATH`, else the one rustup puts in the home folder.
pub fn find_cargo() -> Option<PathBuf> {
    if let Some(started_by) = std::env::var_os("CARGO").filter(|cargo| !cargo.is_empty()) {
        return Some(PathBuf::from(started_by));
    }
    let name: &str = if cfg!(windows) { "cargo.exe" } else { "cargo" };
    program_on_pc(&[name], std::env::home_dir().map(|home| home.join(".cargo").join("bin")))
}

/// The `PATH` for a program that runs `cargo` by its name: this one's, with the
/// folder of the PC's `cargo` (`find_cargo`) at its end. `None`: that folder is
/// in it, or there is no `cargo`.
///
/// Needed on a Mac, where a program started from the Dock has a `PATH` without
/// `~/.cargo/bin`.
pub fn path_with_rust() -> Option<std::ffi::OsString> {
    let folder: PathBuf = find_cargo()?.parent()?.to_path_buf();
    with_new_folders(&std::env::var_os("PATH").unwrap_or_default(), &[folder.into_os_string()])
}

/// Has a program run below the PC's usual priority, one that builds or tests:
/// the window and the person's own builds come first. On a Mac and on Linux the
/// programs it starts get the same, as they do on Windows.
pub(crate) fn at_low_priority(command: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// Windows' own names and numbers for them.
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `nice` alone runs between the fork and the start of the
        // program, as `pre_exec` asks: it allocates nothing and takes no
        // lock.
        unsafe {
            command.pre_exec(|| {
                libc_nice(10);
                Ok(())
            });
        }
        // A group of its own, for `end`.
        command.process_group(0);
    }
}

/// Ends a program started `at_low_priority` and those it runs, such as cargo
/// and its compilers, and waits until it is gone itself.
///
/// Needed as more than an end of that one: on a Mac and on Linux its compilers
/// would go on without it, at the work this is to stop. On Windows cargo
/// itself has them end with it.
pub(crate) fn end(program: &mut Child) {
    kill(program);
    let _ = program.wait();
}

/// `end`, but a thread waits until it is gone.
///
/// Needed on the window's thread: a program that holds much memory takes a
/// second and more to be gone, and the window would stand still.
pub(crate) fn end_behind(mut program: Child) {
    kill(&mut program);
    std::thread::spawn(move || program.wait());
}

fn kill(program: &mut Child) {
    #[cfg(unix)]
    {
        const SIGTERM: i32 = 15;
        libc_kill(-(program.id() as i32), SIGTERM);
    }
    let _ = program.kill();
}

#[cfg(unix)]
unsafe extern "C" {
    #[link_name = "nice"]
    safe fn libc_nice(increment: i32) -> i32;
    #[link_name = "kill"]
    safe fn libc_kill(process: i32, signal: i32) -> i32;
}

/// The lines of cargo's output that say what is wrong, `ERROR_LINES` at most.
fn errors_in(output: &str) -> String {
    let lines: Vec<&str> = output.lines().filter(|line| line.contains("error")).take(ERROR_LINES).collect();
    if lines.is_empty() { output.trim().lines().last().unwrap_or("the build failed").to_string() } else { lines.join("\n") }
}

/// The files listed in a dep-info file of cargo: `<program>: <file> <file>…`,
/// with a space in a path written `\ `.
fn sources_in(listed: &str) -> Vec<PathBuf> {
    let Some((_, files)) = listed.lines().next().and_then(|line| line.split_once(": ")) else { return Vec::new() };
    let mut sources: Vec<PathBuf> = Vec::new();
    let mut path: String = String::new();
    let mut letters = files.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' if letters.peek() == Some(&' ') => path.push(letters.next().unwrap_or(' ')),
            ' ' => {
                if !path.is_empty() {
                    sources.push(PathBuf::from(std::mem::take(&mut path)));
                }
            }
            _ => path.push(letter),
        }
    }
    if !path.is_empty() {
        sources.push(PathBuf::from(path));
    }
    sources
}

/// The files among `sources` in `folder` that were written after `since`.
fn changed_since<'a>(folder: &'a Path, sources: &'a [PathBuf], since: SystemTime) -> impl Iterator<Item = &'a PathBuf> {
    sources.iter().filter(move |file| file.starts_with(folder)).filter(move |file| std::fs::metadata(file).and_then(|file| file.modified()).is_ok_and(|at| at > since))
}

/// Whether a change at `path` asks for a build of the sources in `folder`: a
/// file of its crates or of the workspace's manifest, not of a build's
/// output, nor of what no program is built from (a crate's tests).
///
/// Gotcha: a page file of Storvald's does not, though it is in the program.
/// The window shows it as it is saved, and for one it cannot show it asks
/// (`OwnBuild::page_waits`).
fn asks_for_a_build(folder: &Path, path: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(folder) else { return false };
    if inside.starts_with(PAGE_FILES) {
        return false;
    }
    let parts: Vec<_> = inside.components().map(|part| part.as_os_str().to_string_lossy()).collect();
    match parts.first().map(|part| &**part) {
        Some("crates") => !matches!(parts.get(2).map(|part| &**part), Some("tests" | "benches" | "examples")) && !parts.iter().any(|part| part == "target"),
        Some("Cargo.toml" | "Cargo.lock") => true,
        _ => false,
    }
}

/// What the title bar shows of Storvald's own build.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildLook {
    /// Whether the sources had changed since the running program was built
    /// when the window found them. `None`: not looked yet.
    ///
    /// Needed because the sources' page files go with their Rust code: an
    /// older program that showed them lost the boxes the new code does
    /// without, and filled none of the new ones.
    pub was_behind: Option<bool>,
    /// A build runs, or starts by itself: once the sources are at rest, or
    /// once Claude has ended its turn (`is_waiting_for_claude`).
    pub is_building: bool,
    /// How many files of the sources changed since the last build of them,
    /// or since the running program was built. While one runs, those it
    /// builds.
    pub changes: usize,
    /// Their build waits while Claude is at work.
    pub is_waiting_for_claude: bool,
    /// A program built from the sources waits beside this one: how many of
    /// their files changed since the running one was built.
    pub ready: Option<usize>,
    /// Why the last build gave no program that starts: the build's errors,
    /// or what the program said.
    pub failed: Option<String>,
    /// gogo's own sources changed since the running program was built.
    ///
    /// Needed because the running program reads a page file of the sources
    /// with the gogo it was built with: a word that came to gogo since then
    /// is a mistake to it. From then on the build says whether a page file
    /// is right: without it "Build error" stayed in the title bar over a
    /// file with no mistake, and a press on it built nothing.
    pub is_gogo_changed: bool,
}

/// What the thread hears.
enum Ask {
    /// These files of the sources changed.
    Changed(Vec<PathBuf>),
    /// The project's folder is followed from now on: what changed since the
    /// running program was built is to be built too.
    Begun,
    /// The page file the window shows only once it is built, none.
    PageWaits(Option<PathBuf>),
    /// The person pressed Build.
    Build,
    /// "Auto-build" was turned on or off.
    AutoBuild,
}

/// What is to be built.
#[derive(Default)]
struct Due {
    files: BTreeSet<PathBuf>,
    /// The page file the window shows only once it is built.
    page: Option<PathBuf>,
    /// When the last of them changed.
    changed_at: Option<Instant>,
    /// The person pressed Build, and waits.
    is_pressed: bool,
    /// The build of them failed: the next one is of another change, or of a
    /// press.
    has_failed: bool,
}

impl Due {
    fn is_nothing(&self) -> bool {
        self.files.is_empty() && self.page.is_none()
    }

    /// How many files changed, as the person counts them: the one an editor
    /// wrote and renamed is none.
    fn count(&self) -> usize {
        if self.is_nothing() { 0 } else { self.files.iter().chain(&self.page).filter(|file| file.is_file()).count().max(1) }
    }
}

/// Where Claude is at work on this PC, as far as the sources are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClaudeAt {
    Nowhere,
    AnotherProject,
    TheSources,
}

/// Where Claude is in the middle of its turn, in any program: Storvald, a
/// terminal, another editor.
///
/// Gotcha: for Claude Code a session whose turn is over is at rest, also while
/// its agents work (`OwnBuild::note_chats`).
fn claude_at_work(programs: Option<&dyn Programs>, sources: &Path) -> ClaudeAt {
    // No list: `claude` is not installed.
    let sessions = programs.and_then(|programs| programs.sessions().ok()).unwrap_or_default();
    sessions.iter().filter(|session| !matches!(session.status.as_str(), "" | "idle")).map(|session| if is_in_project(&session.folder, sources) { ClaudeAt::TheSources } else { ClaudeAt::AnotherProject }).max_by_key(|at| *at as u8).unwrap_or(ClaudeAt::Nowhere)
}

/// How much longer sources that are at rest for `rested` wait for their
/// build; zero: it starts.
fn wait_for_claude(claude: ClaudeAt, rested: Duration, look_every: Duration) -> Duration {
    match claude {
        ClaudeAt::Nowhere => Duration::ZERO,
        ClaudeAt::AnotherProject => QUIET_WITH_CLAUDE.saturating_sub(rested).min(look_every),
        ClaudeAt::TheSources => look_every,
    }
}

/// Storvald's own build of the sources in one folder.
pub struct OwnBuild {
    /// The folder of the sources.
    pub folder: PathBuf,
    /// Starts nothing: it says where Claude is at work. `None`: not known.
    programs: Option<Arc<dyn Programs>>,
    look: Mutex<BuildLook>,
    /// The look changed since `take_news`.
    has_news: AtomicBool,
    to_thread: Mutex<Sender<Ask>>,
    /// A change is built by itself; else at a press on Build.
    is_auto: AtomicBool,
    /// Claude works on the sources in a chat of Storvald's, or waits there for
    /// the person's answer (`note_chats`).
    is_claude_in_chats: AtomicBool,
    /// Ends the build that runs.
    is_build_stopped: AtomicBool,
    /// Set by `stop`: no program it built waits from then on.
    is_stopped: AtomicBool,
}

impl OwnBuild {
    /// Follows the sources in `folder`, built by `own` on a thread of its
    /// own: by itself with `is_auto`, else at a press on Build. `waker` has
    /// the window draw a frame when what it shows changed.
    pub fn new(folder: &Path, own: Arc<dyn OwnProgram>, programs: Option<Arc<dyn Programs>>, is_auto: bool, waker: Waker) -> Arc<OwnBuild> {
        let (to_thread, asks): (Sender<Ask>, Receiver<Ask>) = mpsc::channel();
        let build: Arc<OwnBuild> = Arc::new(OwnBuild {
            folder: folder.to_path_buf(),
            programs,
            look: Mutex::new(BuildLook::default()),
            has_news: AtomicBool::new(false),
            to_thread: Mutex::new(to_thread),
            is_auto: AtomicBool::new(is_auto),
            is_claude_in_chats: AtomicBool::new(false),
            is_build_stopped: AtomicBool::new(false),
            is_stopped: AtomicBool::new(false),
        });
        let thread: Arc<OwnBuild> = build.clone();
        // An error: the OS has no thread to give, and nothing is built.
        let _ = std::thread::Builder::new().name("storvald-own-build".to_string()).spawn(move || thread.work(&*own, &asks, &waker));
        build
    }

    /// The folder of the sources' page files: a release build follows them
    /// too (`Files::follow_page_files_in`), so each save of one shows at once.
    /// From the start, unless the program is older than the sources
    /// (`BuildLook::was_behind`): then from the first save on.
    pub fn page_files(&self) -> PathBuf {
        self.folder.join(PAGE_FILES)
    }

    fn look_mut(&self) -> MutexGuard<'_, BuildLook> {
        self.look.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the title bar shows.
    pub fn look(&self) -> BuildLook {
        self.look_mut().clone()
    }

    /// Whether the look changed since the last call.
    pub fn take_news(&self) -> bool {
        self.has_news.swap(false, Ordering::AcqRel)
    }

    /// Builds no more, and a build that runs has no program wait: updates
    /// come from another place now, or the sources' project closed.
    ///
    /// Needed because its thread holds it too: to drop it stops nothing.
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Release);
        // The thread hears that its sender is gone, and ends.
        *self.to_thread.lock().unwrap_or_else(PoisonError::into_inner) = mpsc::channel().0;
    }

    fn ask(&self, ask: Ask) {
        // An error: the thread is gone, and nothing more is built.
        let _ = self.to_thread.lock().unwrap_or_else(PoisonError::into_inner).send(ask);
    }

    /// Hears what changed in the project's folder (`Page::files_changed`).
    /// The folder itself among `changed`: the watch has begun.
    pub fn changed(&self, changed: &[PathBuf]) {
        if changed.iter().any(|path| path == &self.folder) {
            self.ask(Ask::Begun);
        }
        let files: Vec<PathBuf> = changed.iter().filter(|path| asks_for_a_build(&self.folder, path)).cloned().collect();
        if !files.is_empty() {
            self.ask(Ask::Changed(files));
        }
    }

    /// Hears which page file the window shows only once it is built, by its
    /// name (`shell_page.gogo`); `None`: it shows them all, or the one it
    /// does not show has a mistake.
    pub fn page_waits(&self, file: Option<&str>) {
        self.ask(Ask::PageWaits(file.map(|file| self.page_files().join(file))));
    }

    /// Builds what changed now, whoever is at work.
    pub fn build_now(&self) {
        self.ask(Ask::Build);
    }

    /// Has each change built by itself from now on, or none. Turned off, it
    /// ends a build that runs: its changes wait for a press on Build.
    pub fn set_auto(&self, is_auto: bool) {
        self.is_auto.store(is_auto, Ordering::Release);
        self.is_build_stopped.store(!is_auto, Ordering::Release);
        self.ask(Ask::AutoBuild);
    }

    /// Notes whether Claude is at work on the sources in a chat of Storvald's.
    ///
    /// Needed beside Claude Code's own list of its sessions (`claude_at_work`):
    /// that one has a chat at rest whose agents still work.
    pub fn note_chats(&self, do_work: bool) {
        self.is_claude_in_chats.store(do_work, Ordering::Release);
    }

    /// Where Claude is at work now, in a chat or in any other program.
    ///
    /// WARNING: starts a program when no chat works, which takes a fifth of a
    /// second.
    fn claude_at_work(&self) -> ClaudeAt {
        if self.is_claude_in_chats.load(Ordering::Acquire) { ClaudeAt::TheSources } else { claude_at_work(self.programs.as_deref(), &self.folder) }
    }

    /// Changes the look and tells the window, when it is another one now.
    fn show(&self, waker: &Waker, change: impl FnOnce(&mut BuildLook)) {
        {
            let mut look: MutexGuard<'_, BuildLook> = self.look_mut();
            let before: BuildLook = look.clone();
            change(&mut look);
            if *look == before {
                return;
            }
        }
        self.has_news.store(true, Ordering::Release);
        waker.wake();
    }

    /// Builds what changed, by itself or at a press, until `stop` or the
    /// program's end.
    fn work(&self, own: &dyn OwnProgram, asks: &Receiver<Ask>, waker: &Waker) {
        let behind: Vec<PathBuf> = self.changed_since_the_program(own).collect();
        let is_gogo_changed: bool = behind.iter().any(|file| is_gogo_source(&self.folder, file));
        self.show(waker, |look| (look.was_behind, look.is_gogo_changed) = (Some(!behind.is_empty()), is_gogo_changed));
        let mut due: Due = Due::default();
        loop {
            let wait: Option<Duration> = self.wait(&due, own.waits(), waker);
            let ask: Option<Ask> = match wait {
                Some(Duration::ZERO) => None,
                Some(wait) => match asks.recv_timeout(wait) {
                    Ok(ask) => Some(ask),
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match asks.recv() {
                    Ok(ask) => Some(ask),
                    Err(_) => return,
                },
            };
            match ask {
                Some(ask) => self.hear(ask, &mut due, own, waker),
                None => self.build(&mut due, own, waker),
            }
        }
    }

    /// Shows what is due, and says how long it waits: `Some`, then look
    /// again; zero, build it now; `None`, until the next ask.
    fn wait(&self, due: &Due, BuildWaits { quiet, look_every }: BuildWaits, waker: &Waker) -> Option<Duration> {
        let rested: Duration = due.changed_at.map_or(Duration::MAX, |at| at.elapsed());
        let is_auto_due: bool = !due.is_nothing() && !due.has_failed && self.is_auto.load(Ordering::Acquire);
        let mut is_waiting_for_claude: bool = false;
        let wait: Option<Duration> = if due.is_pressed {
            Some(Duration::ZERO)
        } else if !is_auto_due {
            None
        } else if rested < quiet {
            // It goes on saying what it said: Claude, between two saves.
            is_waiting_for_claude = self.look_mut().is_waiting_for_claude;
            Some(quiet - rested)
        } else {
            let wait: Duration = wait_for_claude(self.claude_at_work(), rested, look_every);
            is_waiting_for_claude = !wait.is_zero();
            Some(wait)
        };
        let changes: usize = due.count();
        self.show(waker, |look| {
            (look.is_building, look.changes, look.is_waiting_for_claude) = (wait.is_some(), changes, is_waiting_for_claude);
            // The errors were of the sources as they were.
            if !due.has_failed {
                look.failed = None;
            }
        });
        wait
    }

    /// The files that changed since the running program was built and ask for
    /// a build. None of sources never built: nobody waits for them, and their
    /// first build takes minutes.
    fn changed_since_the_program(&self, own: &dyn OwnProgram) -> impl Iterator<Item = PathBuf> {
        let sources: Vec<PathBuf> = own.sources(&self.folder).unwrap_or_default();
        let changed: Vec<PathBuf> = own.built_at().map(|since| changed_since(&self.folder, &sources, since).filter(|file| asks_for_a_build(&self.folder, file)).cloned().collect()).unwrap_or_default();
        changed.into_iter()
    }

    fn hear(&self, ask: Ask, due: &mut Due, own: &dyn OwnProgram, waker: &Waker) {
        match ask {
            Ask::Changed(files) => {
                self.note_gogo_changed(&files, waker);
                due.files.extend(files);
                (due.changed_at, due.has_failed) = (Some(Instant::now()), false);
            }
            Ask::Begun => {
                let behind: Vec<PathBuf> = self.changed_since_the_program(own).collect();
                self.note_gogo_changed(&behind, waker);
                due.files.extend(behind);
                due.changed_at.get_or_insert_with(Instant::now);
            }
            Ask::PageWaits(page) => {
                if page.is_some() && page != due.page {
                    (due.changed_at, due.has_failed) = (Some(Instant::now()), false);
                }
                due.page = page;
                due.has_failed &= !due.is_nothing();
            }
            Ask::Build => due.is_pressed = !due.is_nothing(),
            // `wait` reads the side it is on.
            Ask::AutoBuild => {}
        }
    }

    /// Says in the look that gogo's own sources changed, when one of
    /// `changed` is of them (`BuildLook::is_gogo_changed`). It stays said: the
    /// running program is as old as it was.
    fn note_gogo_changed(&self, changed: &[PathBuf], waker: &Waker) {
        if changed.iter().any(|file| is_gogo_source(&self.folder, file)) {
            self.show(waker, |look| look.is_gogo_changed = true);
        }
    }

    /// Builds what is due and waits for the build. Its changes stay due when
    /// it was stopped or failed.
    ///
    /// A build nobody pressed for ends once Claude starts to work on the
    /// sources: beside Claude's own builds and tests it slows both, and it
    /// would be of half a change.
    fn build(&self, due: &mut Due, own: &dyn OwnProgram, waker: &Waker) {
        let building: Due = std::mem::take(due);
        self.is_build_stopped.store(false, Ordering::Release);
        // Turned off since `wait` read it.
        if !building.is_pressed && !self.is_auto.load(Ordering::Acquire) {
            *due = building;
            return;
        }
        let changes: usize = building.count();
        self.show(waker, |look| (look.is_building, look.changes, look.is_waiting_for_claude) = (true, changes, false));
        let look_every: Duration = own.waits().look_every;
        let (looked_at, is_claude_there): (Cell<Instant>, Cell<bool>) = (Cell::new(Instant::now()), Cell::new(false));
        let gives_way = || {
            if !building.is_pressed && !is_claude_there.get() {
                let is_look_due: bool = looked_at.get().elapsed() >= look_every;
                if is_look_due || self.is_claude_in_chats.load(Ordering::Acquire) {
                    is_claude_there.set(self.claude_at_work() == ClaudeAt::TheSources);
                    looked_at.set(Instant::now());
                }
            }
            is_claude_there.get()
        };
        let is_ended = || self.is_build_stopped.load(Ordering::Acquire) || self.is_stopped.load(Ordering::Acquire) || gives_way();
        let outcome: Result<Option<usize>, String> = own.build(&self.folder, &is_ended).and_then(|built| {
            let changes: usize = own.built_at().map_or(1, |since| changed_since(&self.folder, &built.sources, since).count());
            if changes == 0 || self.is_stopped.load(Ordering::Acquire) {
                return Ok(None);
            }
            own.prepare(&built.program).map(|()| Some(changes))
        });
        let was_stopped: bool = is_ended();
        if outcome.is_err() {
            *due = Due { is_pressed: false, has_failed: !was_stopped, ..building };
        }
        let changes: usize = due.count();
        self.show(waker, |look| {
            (look.is_building, look.changes) = (false, changes);
            match outcome {
                Ok(ready) => (look.ready, look.failed) = (ready, None),
                Err(_) if was_stopped => {}
                Err(why) => look.failed = Some(why),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use turbodot::updates::ProgramFile;

    use super::*;
    use std::time::Instant;

    #[test]
    fn the_files_a_program_was_built_from_are_read_from_cargos_list() {
        let listed: &str = "C:\\s\\target\\release-incremental\\storvald.exe: C:\\s\\crates\\storvald\\src\\lib.rs C:\\My\\ Files\\a.rs C:\\s\\Cargo.toml\n\nC:\\s\\crates\\storvald\\src\\lib.rs:\n";
        assert_eq!(sources_in(listed), [PathBuf::from("C:\\s\\crates\\storvald\\src\\lib.rs"), PathBuf::from("C:\\My Files\\a.rs"), PathBuf::from("C:\\s\\Cargo.toml")]);
        assert!(sources_in("").is_empty());
    }

    #[test]
    fn only_the_crates_and_the_workspaces_manifest_ask_for_a_build() {
        let folder: &Path = Path::new("/s");
        let asks = |path: &str| asks_for_a_build(folder, Path::new(path));
        assert!(asks("/s/crates/storvald/src/lib.rs") && asks("/s/crates/storvald/build.rs") && asks("/s/crates/gogo-ui/src/tests/a.rs") && asks("/s/Cargo.toml") && asks("/s/Cargo.lock"));
        assert!(!asks("/s/docs/todo-updates.md") && !asks("/s/target/release/storvald.exe") && !asks("/s/crates/x/target/a") && !asks("/elsewhere/crates/a.rs") && !asks("/s"));
        assert!(!asks("/s/crates/storvald/ui/home_page.gogo") && !asks("/s/crates/storvald/ui"), "the window shows its pages as they are saved");
        assert!(!asks("/s/crates/storvald/tests/home.rs") && !asks("/s/crates/gogo-ui/benches/a.rs") && !asks("/s/crates/x/examples/a.rs"), "in no program");
    }

    /// Claude in the sources is waited for until its turn ends; in another
    /// project the sources rest 30 s; an idle one is nowhere at work.
    #[test]
    fn a_build_waits_as_long_as_claude_may_change_the_sources() {
        let ms = Duration::from_millis;
        assert_eq!(wait_for_claude(ClaudeAt::Nowhere, ms(2000), LOOK_EVERY), Duration::ZERO);
        assert_eq!(wait_for_claude(ClaudeAt::AnotherProject, ms(2000), LOOK_EVERY), LOOK_EVERY);
        assert_eq!(wait_for_claude(ClaudeAt::AnotherProject, ms(28_000), LOOK_EVERY), ms(2000));
        assert_eq!(wait_for_claude(ClaudeAt::AnotherProject, ms(30_000), LOOK_EVERY), Duration::ZERO);
        assert_eq!(wait_for_claude(ClaudeAt::TheSources, Duration::from_secs(3600), LOOK_EVERY), LOOK_EVERY);
        assert_eq!(claude_at_work(None, Path::new("/s")), ClaudeAt::Nowhere);
    }

    #[test]
    fn a_failed_build_says_its_errors() {
        let output: &str = "   Compiling storvald v0.6.0\ncrates\\storvald\\src\\lib.rs:3:5: error[E0425]: cannot find value `x` in this scope\nerror: could not compile `storvald` (lib) due to 1 previous error\n";
        assert_eq!(errors_in(output), "crates\\storvald\\src\\lib.rs:3:5: error[E0425]: cannot find value `x` in this scope\nerror: could not compile `storvald` (lib) due to 1 previous error");
        assert_eq!(errors_in("cargo was killed\n"), "cargo was killed");
    }

    /// A build that takes as long as it is told, of sources in a folder of
    /// the test's own, written at the time the test says.
    struct StandIn {
        folder: PathBuf,
        builds: Mutex<Vec<Instant>>,
        takes: Duration,
        /// What the next build gives: an error, or files written that many.
        gives: Mutex<Result<usize, String>>,
        prepared: Mutex<usize>,
        /// The sources were built before, from the files of `build`.
        was_built: bool,
    }

    impl StandIn {
        fn new(name: &str, was_built: bool) -> Arc<StandIn> {
            let folder: PathBuf = std::env::temp_dir().join(format!("storvald_own_build_{name}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(folder.join("crates")).expect("a test folder can be made");
            Arc::new(StandIn { folder, builds: Mutex::new(Vec::new()), takes: Duration::ZERO, gives: Mutex::new(Ok(2)), prepared: Mutex::new(0), was_built })
        }
    }

    fn files_of(folder: &Path) -> Vec<PathBuf> {
        (0..3).map(|n| folder.join("crates").join(format!("{n}.rs"))).collect()
    }

    impl OwnProgram for StandIn {
        fn build(&self, folder: &Path, _is_stopped: &dyn Fn() -> bool) -> Result<Built, String> {
            self.builds.lock().unwrap().push(Instant::now());
            std::thread::sleep(self.takes);
            let written: usize = self.gives.lock().unwrap().clone()?;
            let sources: Vec<PathBuf> = files_of(folder);
            for file in &sources[..written] {
                std::fs::write(file, "fn main() {}").unwrap();
            }
            Ok(Built { program: folder.join("storvald.exe"), sources })
        }

        fn sources(&self, folder: &Path) -> Option<Vec<PathBuf>> {
            self.was_built.then(|| files_of(folder))
        }

        fn built_at(&self) -> Option<SystemTime> {
            Some(SystemTime::now() - Duration::from_secs(1))
        }
    }

    impl ProgramFile for StandIn {
        fn prepare(&self, _program: &Path) -> Result<(), String> {
            *self.prepared.lock().unwrap() += 1;
            Ok(())
        }

        fn swap_in(&self) -> Result<(), String> {
            Ok(())
        }

        fn has_version_before(&self) -> bool {
            false
        }

        fn go_back(&self) -> Result<(), String> {
            Ok(())
        }
    }

    /// A build of the folder of `own`, once it knows whether the running
    /// program is older than the sources.
    fn begun(own: &Arc<StandIn>) -> Arc<OwnBuild> {
        let build: Arc<OwnBuild> = OwnBuild::new(&own.folder, own.clone(), None, true, Waker::for_test(|| {}));
        let began: Instant = Instant::now();
        while !build.take_news() {
            assert!(began.elapsed() < Duration::from_secs(10), "it looks");
            std::thread::sleep(Duration::from_millis(5));
        }
        build
    }

    /// Waits until `build` has news and is no longer building, 10 s at most.
    fn settled(build: &OwnBuild) -> BuildLook {
        let began: Instant = Instant::now();
        while began.elapsed() < Duration::from_secs(10) {
            let look: BuildLook = build.look();
            if build.take_news() && !look.is_building && (look.changes == 0 || look.failed.is_some()) {
                return look;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no build ended: {:?}", build.look());
    }

    /// Red when each save starts a build of its own, or a build is not ready
    /// with the count of the files it changed.
    #[test]
    fn changes_in_a_row_are_one_build_that_waits_ready() {
        let own: Arc<StandIn> = StandIn::new("row", false);
        let build: Arc<OwnBuild> = begun(&own);
        let source: PathBuf = own.folder.join("crates").join("0.rs");
        for _ in 0..3 {
            build.changed(std::slice::from_ref(&source));
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(settled(&build), BuildLook { was_behind: Some(false), ready: Some(2), ..BuildLook::default() });
        assert_eq!(own.builds.lock().unwrap().len(), 1);
        assert_eq!(*own.prepared.lock().unwrap(), 1);
        *own.gives.lock().unwrap() = Err("lib.rs:3:5: error".to_string());
        build.changed(std::slice::from_ref(&source));
        assert_eq!(settled(&build), BuildLook { ready: Some(2), failed: Some("lib.rs:3:5: error".to_string()), changes: 1, was_behind: Some(false), ..BuildLook::default() }, "the program built before still waits");
        let _ = std::fs::remove_dir_all(&own.folder);
    }

    /// Red when a program built after updates come from another place waits
    /// all the same, in the file GitHub's is to wait in, or when changes are
    /// still built.
    #[test]
    fn a_stopped_build_has_nothing_wait() {
        let mut own: Arc<StandIn> = StandIn::new("stopped", false);
        Arc::get_mut(&mut own).expect("nobody else has it").takes = Duration::from_millis(300);
        let build: Arc<OwnBuild> = begun(&own);
        let source: PathBuf = own.folder.join("crates").join("0.rs");
        build.changed(std::slice::from_ref(&source));
        let began: Instant = Instant::now();
        while own.builds.lock().unwrap().is_empty() {
            assert!(began.elapsed() < Duration::from_secs(10), "it builds");
            std::thread::sleep(Duration::from_millis(10));
        }
        build.stop();
        build.changed(std::slice::from_ref(&source));
        assert_eq!(settled(&build), BuildLook { was_behind: Some(false), ..BuildLook::default() });
        assert_eq!(*own.prepared.lock().unwrap(), 0);
        std::thread::sleep(QUIET + Duration::from_millis(500));
        assert_eq!(own.builds.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&own.folder);
    }

    /// Red when a first look at the folder builds sources never built before:
    /// a first build takes minutes, and nobody asked for it yet.
    #[test]
    fn the_first_look_builds_only_sources_built_before() {
        let never: Arc<StandIn> = StandIn::new("never", false);
        let build: Arc<OwnBuild> = begun(&never);
        build.changed(std::slice::from_ref(&never.folder));
        build.changed(&[never.folder.join("docs").join("a.md")]);
        std::thread::sleep(QUIET + Duration::from_millis(500));
        assert!(never.builds.lock().unwrap().is_empty());
        // Built before, and changed since the running program was built.
        let before: Arc<StandIn> = StandIn::new("before", true);
        let build: Arc<OwnBuild> = begun(&before);
        build.changed(std::slice::from_ref(&before.folder));
        std::thread::sleep(QUIET + Duration::from_millis(500));
        assert!(before.builds.lock().unwrap().is_empty(), "none of the files is there: nothing changed");
        std::fs::write(before.folder.join("crates").join("1.rs"), "fn main() {}").unwrap();
        build.changed(std::slice::from_ref(&before.folder));
        assert_eq!(settled(&build).ready, Some(2));
        assert_eq!(before.builds.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&never.folder);
        let _ = std::fs::remove_dir_all(&before.folder);
    }
}
