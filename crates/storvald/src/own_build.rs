//! Storvald builds itself (docs/todo-updates.md/UP5): with "Local build"
//! picked in Settings and its own sources open as a project, a change to them
//! is built on a thread, and the program that comes of it waits beside the
//! running one (`update`) until the person presses Update.
//!
//! The build is cargo's, with a profile of its own (`PROFILE`): about as fast
//! as a debug build, for a program as fast as a release one. Its folder in
//! `target` is its own too, so it never waits for a build in a terminal, nor
//! one of them for it. It runs at a low priority: Claude's own builds and the
//! window come first.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use crate::claude_code::{ProgramStart, left_out_of, own_variables};
use crate::needed::program_on_pc;
use crate::session_watch::Wake;
use crate::update::OwnProgram;

/// The cargo profile Storvald builds itself with (the workspace's
/// `Cargo.toml`).
pub const PROFILE: &str = "release-incremental";

/// How long the sources stay as they are before a build starts: a person
/// who saves three files in a row gets one build.
const QUIET: Duration = Duration::from_secs(2);

/// How many lines of a failed build's errors are kept.
const ERROR_LINES: usize = 20;

/// Where Storvald's page files are in its sources (`OwnBuild::page_files`).
pub const PAGE_FILES: &str = "crates/storvald/ui";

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

    /// Builds the program and waits for the build.
    ///
    /// Returns it and what it was built from; or the build's errors.
    pub fn run(&self) -> Result<Built, String> {
        let mut command: std::process::Command = std::process::Command::new(cargo());
        command.args(CargoBuild::args()).args(["--color", "never", "--message-format", "short"]).current_dir(&self.folder).stdin(std::process::Stdio::null());
        at_low_priority(&mut command);
        let output: std::process::Output = command.output().map_err(|e| format!("cargo: {e}"))?;
        if !output.status.success() {
            return Err(errors_in(&String::from_utf8_lossy(&output.stderr)));
        }
        let listed: String = std::fs::read_to_string(self.dep_info()).map_err(|e| format!("{}: {e}", self.dep_info().display()))?;
        Ok(Built { program: self.program(), sources: sources_in(&listed) })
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

/// Has the build run below the PC's usual priority: the window and the
/// person's own builds come first. On a Mac and on Linux the programs it
/// starts get the same, as they do on Windows.
fn at_low_priority(command: &mut std::process::Command) {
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
    }
}

#[cfg(unix)]
unsafe extern "C" {
    #[link_name = "nice"]
    safe fn libc_nice(increment: i32) -> i32;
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

/// How many of `sources` in `folder` were written after `since`.
fn changes_since(folder: &Path, sources: &[PathBuf], since: SystemTime) -> usize {
    sources.iter().filter(|file| file.starts_with(folder)).filter(|file| std::fs::metadata(file).and_then(|file| file.modified()).is_ok_and(|at| at > since)).count()
}

/// Whether a change at `path` may change the program built from the sources
/// in `folder`: a file of its crates or of the workspace's manifest, not of a
/// build's output.
fn may_change_the_program(folder: &Path, path: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(folder) else { return false };
    let mut parts = inside.components().map(|part| part.as_os_str().to_string_lossy());
    match parts.next().as_deref() {
        Some("crates") => !parts.any(|part| part == "target"),
        Some("Cargo.toml" | "Cargo.lock") => true,
        _ => false,
    }
}

/// What the title bar shows of Storvald's own build.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildLook {
    pub is_building: bool,
    /// A program built from the sources waits beside this one: how many of
    /// their files changed since the running one was built.
    pub ready: Option<usize>,
    /// Why the last build gave no program that starts: the build's errors,
    /// or what the program said.
    pub failed: Option<String>,
}

/// What the thread hears.
enum Ask {
    /// Something changed in the sources.
    Changed,
    /// The project's folder is followed from now on: build when the sources
    /// were built before, else wait for a change.
    Begun,
}

/// Storvald's own build of the sources in one folder.
pub struct OwnBuild {
    /// The folder of the sources.
    pub folder: PathBuf,
    look: Mutex<BuildLook>,
    /// The look changed since `take_news`.
    has_news: AtomicBool,
    to_thread: Mutex<Sender<Ask>>,
    /// Set by `stop`: no program it built waits from then on.
    is_stopped: AtomicBool,
}

impl OwnBuild {
    /// Follows the sources in `folder`, built by `own` on a thread of its
    /// own. `wake` has the window draw a frame when what it shows changed.
    pub fn new(folder: &Path, own: Arc<dyn OwnProgram>, wake: Option<Wake>) -> Arc<OwnBuild> {
        let (to_thread, asks): (Sender<Ask>, Receiver<Ask>) = mpsc::channel();
        let build: Arc<OwnBuild> = Arc::new(OwnBuild { folder: folder.to_path_buf(), look: Mutex::new(BuildLook::default()), has_news: AtomicBool::new(false), to_thread: Mutex::new(to_thread), is_stopped: AtomicBool::new(false) });
        let thread: Arc<OwnBuild> = build.clone();
        // An error: the OS has no thread to give, and nothing is built.
        let _ = std::thread::Builder::new().name("storvald-own-build".to_string()).spawn(move || thread.work(&*own, &asks, wake.as_ref()));
        build
    }

    /// The folder of the sources' page files: a release build follows them
    /// too (`Files::follow_page_files`), so each save of one shows at once.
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

    /// Hears what changed in the project's folder (`Page::files_changed`).
    /// The folder itself among `changed`: the watch has begun.
    pub fn changed(&self, changed: &[PathBuf]) {
        let ask: Option<Ask> = if changed.iter().any(|path| path == &self.folder) {
            Some(Ask::Begun)
        } else {
            changed.iter().any(|path| may_change_the_program(&self.folder, path)).then_some(Ask::Changed)
        };
        if let Some(ask) = ask {
            // An error: the thread is gone, and nothing more is built.
            let _ = self.to_thread.lock().unwrap_or_else(PoisonError::into_inner).send(ask);
        }
    }

    /// Changes the look and tells the window.
    fn show(&self, wake: Option<&Wake>, change: impl FnOnce(&mut BuildLook)) {
        change(&mut self.look_mut());
        self.has_news.store(true, Ordering::Release);
        if let Some(wake) = wake {
            wake();
        }
    }

    /// Builds after each change, once the sources were left as they are for
    /// `QUIET`, until `stop` or the program's end.
    fn work(&self, own: &dyn OwnProgram, asks: &Receiver<Ask>, wake: Option<&Wake>) {
        while let Ok(ask) = asks.recv() {
            let mut is_due: bool = matches!(ask, Ask::Changed) || own.was_built(&self.folder);
            loop {
                match asks.recv_timeout(QUIET) {
                    Ok(Ask::Changed) => is_due = true,
                    Ok(Ask::Begun) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if !is_due {
                continue;
            }
            self.show(wake, |look| look.is_building = true);
            let outcome: Result<Option<usize>, String> = own.build(&self.folder).and_then(|built| {
                let changes: usize = own.built_at().map_or(1, |since| changes_since(&self.folder, &built.sources, since));
                if changes == 0 || self.is_stopped.load(Ordering::Acquire) {
                    return Ok(None);
                }
                own.prepare(&built.program).map(|()| Some(changes))
            });
            self.show(wake, |look| {
                look.is_building = false;
                match outcome {
                    Ok(ready) => (look.ready, look.failed) = (ready, None),
                    Err(why) => look.failed = Some(why),
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn the_files_a_program_was_built_from_are_read_from_cargos_list() {
        let listed: &str = "C:\\s\\target\\release-incremental\\storvald.exe: C:\\s\\crates\\storvald\\src\\lib.rs C:\\My\\ Files\\a.rs C:\\s\\Cargo.toml\n\nC:\\s\\crates\\storvald\\src\\lib.rs:\n";
        assert_eq!(sources_in(listed), [PathBuf::from("C:\\s\\crates\\storvald\\src\\lib.rs"), PathBuf::from("C:\\My Files\\a.rs"), PathBuf::from("C:\\s\\Cargo.toml")]);
        assert!(sources_in("").is_empty());
    }

    #[test]
    fn only_the_crates_and_the_workspaces_manifest_change_the_program() {
        let folder: &Path = Path::new("/s");
        let changes = |path: &str| may_change_the_program(folder, Path::new(path));
        assert!(changes("/s/crates/storvald/src/lib.rs") && changes("/s/crates/storvald/ui/home_page.gogo") && changes("/s/Cargo.toml") && changes("/s/Cargo.lock"));
        assert!(!changes("/s/docs/todo-updates.md") && !changes("/s/target/release/storvald.exe") && !changes("/s/crates/x/target/a") && !changes("/elsewhere/crates/a.rs") && !changes("/s"));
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

    impl OwnProgram for StandIn {
        fn build(&self, folder: &Path) -> Result<Built, String> {
            self.builds.lock().unwrap().push(Instant::now());
            std::thread::sleep(self.takes);
            let written: usize = self.gives.lock().unwrap().clone()?;
            let sources: Vec<PathBuf> = (0..3).map(|n| folder.join("crates").join(format!("{n}.rs"))).collect();
            for file in &sources[..written] {
                std::fs::write(file, "fn main() {}").unwrap();
            }
            Ok(Built { program: folder.join("storvald.exe"), sources })
        }

        fn was_built(&self, _folder: &Path) -> bool {
            self.was_built
        }

        fn built_at(&self) -> Option<SystemTime> {
            Some(SystemTime::now() - Duration::from_secs(1))
        }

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

        fn open_beside(&self, _program: &Path, _data: &Path) -> Result<(), String> {
            Ok(())
        }
    }

    /// Waits until `build` has news and is no longer building, 10 s at most.
    fn settled(build: &OwnBuild) -> BuildLook {
        let began: Instant = Instant::now();
        while began.elapsed() < Duration::from_secs(10) {
            if build.take_news() && !build.look().is_building {
                return build.look();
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
        let build: Arc<OwnBuild> = OwnBuild::new(&own.folder, own.clone(), None);
        let source: PathBuf = own.folder.join("crates").join("0.rs");
        for _ in 0..3 {
            build.changed(std::slice::from_ref(&source));
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(settled(&build), BuildLook { is_building: false, ready: Some(2), failed: None });
        assert_eq!(own.builds.lock().unwrap().len(), 1);
        assert_eq!(*own.prepared.lock().unwrap(), 1);
        *own.gives.lock().unwrap() = Err("lib.rs:3:5: error".to_string());
        build.changed(std::slice::from_ref(&source));
        assert_eq!(settled(&build), BuildLook { is_building: false, ready: Some(2), failed: Some("lib.rs:3:5: error".to_string()) }, "the program built before still waits");
        let _ = std::fs::remove_dir_all(&own.folder);
    }

    /// Red when a program built after updates come from another place waits
    /// all the same, in the file GitHub's is to wait in, or when changes are
    /// still built.
    #[test]
    fn a_stopped_build_has_nothing_wait() {
        let mut own: Arc<StandIn> = StandIn::new("stopped", false);
        Arc::get_mut(&mut own).expect("nobody else has it").takes = Duration::from_millis(300);
        let build: Arc<OwnBuild> = OwnBuild::new(&own.folder, own.clone(), None);
        let source: PathBuf = own.folder.join("crates").join("0.rs");
        build.changed(std::slice::from_ref(&source));
        let began: Instant = Instant::now();
        while own.builds.lock().unwrap().is_empty() {
            assert!(began.elapsed() < Duration::from_secs(10), "it builds");
            std::thread::sleep(Duration::from_millis(10));
        }
        build.stop();
        build.changed(std::slice::from_ref(&source));
        assert_eq!(settled(&build), BuildLook::default());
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
        let build: Arc<OwnBuild> = OwnBuild::new(&never.folder, never.clone(), None);
        build.changed(std::slice::from_ref(&never.folder));
        build.changed(&[never.folder.join("docs").join("a.md")]);
        std::thread::sleep(QUIET + Duration::from_millis(500));
        assert!(never.builds.lock().unwrap().is_empty());
        let before: Arc<StandIn> = StandIn::new("before", true);
        *before.gives.lock().unwrap() = Ok(0);
        let build: Arc<OwnBuild> = OwnBuild::new(&before.folder, before.clone(), None);
        build.changed(std::slice::from_ref(&before.folder));
        assert_eq!(settled(&build), BuildLook::default(), "built, and nothing changed since the running program");
        assert_eq!(before.builds.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&never.folder);
        let _ = std::fs::remove_dir_all(&before.folder);
    }
}
