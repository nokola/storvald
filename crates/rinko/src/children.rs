//! What this process starts: cargo, and each rustc, linker and build script that
//! cargo starts.
//!
//! They can end with this process. Needed because cargo goes on when Rinko is
//! gone, and keeps every other cargo out of its build folder until it is done.
//!
//! And they can let other programs go first.

use std::io;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// Ends this process and all that it has started since `hold`. No other end of a
/// Rinko has its exit code, or lack of one.
pub use system::end_all;
/// From now on what this process starts ends with it, whatever ends it.
pub use system::hold;
/// A program, with all that it starts.
pub use system::Family;
/// What was started goes on after all.
///
/// Needed on Windows: Microsoft's linker leaves a process running that other
/// builds use too.
pub use system::let_go;

static LET_OTHERS_GO_FIRST: AtomicBool = AtomicBool::new(false);

/// From now on what a cargo builds for this process runs only when no other
/// program wants the processor.
///
/// Not the cargo itself before that: it holds a lock then that every cargo of the
/// computer waits for, and on a busy computer would hold it for minutes.
pub fn let_others_go_first() {
    LET_OTHERS_GO_FIRST.store(true, Ordering::Relaxed);
}

/// Whether `let_others_go_first` was called.
pub fn others_go_first() -> bool {
    LET_OTHERS_GO_FIRST.load(Ordering::Relaxed)
}

/// A cargo that lets others go first once it builds.
pub struct Polite(system::Family);

const TIME_BETWEEN_STEPS: Duration = Duration::from_secs(1);

impl Polite {
    /// Starts the cargo. `None`: nobody asked for a polite one.
    pub fn start(cargo: &mut Command) -> io::Result<(Child, Option<Polite>)> {
        if !others_go_first() {
            return Ok((cargo.spawn()?, None));
        }
        let (child, family) = system::Family::start(cargo)?;
        Ok((child, Some(Polite(family))))
    }

    /// Has the cargo, and all that it starts, let others go first once `builds` says
    /// so for the first time. Returns when nobody can say so any more. Where the
    /// system says no, they run like all others.
    ///
    /// Again each second, and each time that `builds` says so. Needed on Linux and
    /// macOS: what the cargo starts at that very moment can miss it, and a build
    /// script can run for minutes before cargo has another word to say.
    pub fn step_back_while(&self, builds: &Receiver<()>) {
        if builds.recv().is_err() {
            return;
        }
        loop {
            self.0.lower();
            if builds.recv_timeout(TIME_BETWEEN_STEPS) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
        }
    }
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::OnceLock;

    /// Windows ends all processes in it when nobody holds it any more.
    static HELD: OnceLock<Job> = OnceLock::new();

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const JOB_OBJECT_LIMIT_PRIORITY_CLASS: u32 = 0x20;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
    const CREATE_SUSPENDED: u32 = 0x4;

    /// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`.
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        times: [i64; 2],
        flags: u32,
        working_set: [usize; 2],
        most_processes: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
        counted: [u64; 6],
        memory: [usize; 4],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> isize;
        fn SetInformationJobObject(job: isize, kind: i32, information: *const c_void, bytes: u32) -> i32;
        fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
        fn GetCurrentProcess() -> isize;
        fn TerminateJobObject(job: isize, code: u32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtResumeProcess(process: isize) -> i32;
    }

    /// Processes, and all that they start.
    struct Job(isize);

    impl Job {
        fn new() -> Job {
            // SAFETY: a job without a name, which nobody else can have.
            Job(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) })
        }

        /// Where the system says no, the process goes on as it always did.
        fn add(&self, process: isize) {
            // SAFETY: both are handles, or numbers that Windows refuses.
            unsafe { AssignProcessToJobObject(self.0, process) };
        }

        fn limit(&self, flags: u32) {
            let limits = Limits { flags, priority_class: BELOW_NORMAL_PRIORITY_CLASS, ..Limits::default() };
            // SAFETY: `limits` is what Windows reads for this kind, and as long.
            unsafe { SetInformationJobObject(self.0, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, (&raw const limits).cast(), size_of::<Limits>() as u32) };
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: nobody else has the handle.
            unsafe { CloseHandle(self.0) };
        }
    }

    pub fn hold() {
        HELD.get_or_init(|| {
            let job = Job::new();
            job.limit(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE);
            // SAFETY: it gives a number that stands for this process.
            job.add(unsafe { GetCurrentProcess() });
            job
        });
    }

    pub fn let_go() {
        if let Some(job) = HELD.get() {
            job.limit(0);
        }
    }

    pub fn end_all() -> ! {
        std::process::exit(3)
    }

    /// Needed because the cargo that Rinko starts can be rustup's, which starts
    /// the real one: another priority for the first is not one for the second.
    pub struct Family(Job);

    impl Family {
        pub fn start(command: &mut Command) -> io::Result<(Child, Family)> {
            // It waits until it is in the job: what it had started before would
            // never be.
            let child: Child = command.creation_flags(CREATE_SUSPENDED).spawn()?;
            let (job, process): (Job, isize) = (Job::new(), child.as_raw_handle() as isize);
            job.add(process);
            // SAFETY: the process was just started, and `child` holds it.
            unsafe { NtResumeProcess(process) };
            Ok((child, Family(job)))
        }

        pub fn lower(&self) {
            self.0.limit(JOB_OBJECT_LIMIT_PRIORITY_CLASS);
        }

        /// Ends all of it at once. End its `Child` too.
        pub fn end(&self) {
            // SAFETY: the job is this one's own.
            unsafe { TerminateJobObject(self.0.0, 1) };
        }
    }
}

#[cfg(not(windows))]
mod system {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;

    unsafe extern "C" {
        fn setpgid(process: i32, group: i32) -> i32;
        fn kill(process: i32, signal: i32) -> i32;
        fn setpriority(which: i32, who: u32, nice: i32) -> i32;
    }

    const SIGTERM: i32 = 15;
    const PRIO_PROCESS: i32 = 0;
    const PRIO_PGRP: i32 = 1;
    const NICEST: i32 = 19;

    /// Two shells that wait until this process is gone.
    struct Held {
        /// The first of a group that polite cargos are in, with all they start.
        polite: Child,
        /// Ends that group then, and the one that this process and all its other
        /// children are in.
        ///
        /// Needed because a process that is killed can't end its children itself.
        watcher: Child,
    }

    static HELD: Mutex<Option<Held>> = Mutex::new(None);

    pub fn hold() {
        // SAFETY: this process starts a group of its own, which its children are in.
        unsafe { setpgid(0, 0) };
        let held = || {
            let polite: Child = shell("read _").process_group(0).spawn()?;
            let watcher: Child = shell(&format!("read _; kill -s TERM -- -{}; kill -s TERM 0", polite.id())).spawn()?;
            Ok::<_, io::Error>(Held { polite, watcher })
        };
        *HELD.lock().unwrap() = held().ok();
    }

    /// `read` in it waits until nobody can write to it any more, and only this
    /// process can.
    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        command
    }

    pub fn let_go() {
        let Some(Held { polite, watcher }) = HELD.lock().unwrap().take() else { return };
        for mut shell in [watcher, polite] {
            _ = shell.kill();
            _ = shell.wait();
        }
    }

    pub fn end_all() -> ! {
        if let Some(held) = HELD.lock().unwrap().as_ref() {
            // SAFETY: a number below zero is a group, which `held.polite` keeps.
            unsafe { kill(-(held.polite.id() as i32), SIGTERM) };
        }
        // SAFETY: 0 is the group of this process.
        unsafe { kill(0, SIGTERM) };
        std::process::exit(1)
    }

    pub struct Family {
        which: i32,
        who: u32,
    }

    impl Family {
        /// Without `hold` it is the cargo alone: a group of its own would not hear
        /// of a person's Ctrl+C.
        pub fn start(command: &mut Command) -> io::Result<(Child, Family)> {
            let group: Option<u32> = HELD.lock().unwrap().as_ref().map(|held| held.polite.id());
            if let Some(group) = group {
                command.process_group(group as i32);
            }
            let child: Child = command.spawn()?;
            let family = group.map_or(Family { which: PRIO_PROCESS, who: child.id() }, |group| Family { which: PRIO_PGRP, who: group });
            Ok((child, family))
        }

        /// Of a cargo alone, what it started before keeps its priority. On Linux
        /// only its first thread gets the new one: that is where cargo starts all
        /// others.
        pub fn lower(&self) {
            // SAFETY: it changes only how those processes are chosen.
            unsafe { setpriority(self.which, self.who, NICEST) };
        }

        /// See Windows. Here a cargo that runs a program becomes that program, so
        /// its `Child` is all there is to end.
        pub fn end(&self) {}
    }
}
