//! What this process starts: cargo, and each rustc, linker and build script that
//! cargo starts.
//!
//! They can end with this process. Needed because cargo goes on when Rinko is
//! gone, and keeps every other cargo out of its build folder until it is done.
//!
//! And they can let other programs go first.

use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};

/// Ends this process and all that it has started since `hold`.
pub use system::end_all;
/// From now on what this process starts ends with it, whatever ends it.
pub use system::hold;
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

/// A cargo that lets others go first once it builds.
pub struct Polite(system::Family);

impl Polite {
    /// Call it as soon as `cargo` has started. `None`: nobody asked for it.
    pub fn of(cargo: &Child) -> Option<Polite> {
        LET_OTHERS_GO_FIRST.load(Ordering::Relaxed).then(|| Polite(system::Family::of(cargo)))
    }

    /// Has the cargo, and all that it starts from now on, let others go first.
    /// Where the system says no, they run like all others.
    pub fn step_back(&self) {
        self.0.lower();
    }
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;

    /// Windows ends all processes in it when nobody holds it any more.
    static HELD: OnceLock<Job> = OnceLock::new();

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const JOB_OBJECT_LIMIT_PRIORITY_CLASS: u32 = 0x20;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;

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
        fn CloseHandle(handle: isize) -> i32;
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
        std::process::exit(1)
    }

    /// Needed because the cargo that Rinko starts can be rustup's, which starts
    /// the real one: another priority for the first is not one for the second.
    pub struct Family(Job);

    impl Family {
        pub fn of(child: &Child) -> Family {
            let job = Job::new();
            job.add(child.as_raw_handle() as isize);
            Family(job)
        }

        pub fn lower(&self) {
            self.0.limit(JOB_OBJECT_LIMIT_PRIORITY_CLASS);
        }
    }
}

#[cfg(not(windows))]
mod system {
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;

    unsafe extern "C" {
        fn setpgid(process: i32, group: i32) -> i32;
        fn kill(process: i32, signal: i32) -> i32;
        fn setpriority(which: i32, who: u32, nice: i32) -> i32;
    }

    const SIGTERM: i32 = 15;
    const PRIO_PROCESS: i32 = 0;
    const NICEST: i32 = 19;

    /// Ends the group once this process is gone.
    ///
    /// Needed because a process that is killed can't end its children itself.
    static WATCHER: Mutex<Option<Child>> = Mutex::new(None);

    pub fn hold() {
        // SAFETY: this process starts a group of its own, which its children are in.
        unsafe { setpgid(0, 0) };
        // `read` waits until nobody can write to it any more, and only this process
        // can.
        let watcher = Command::new("sh").args(["-c", "read _; kill -TERM 0"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        *WATCHER.lock().unwrap() = watcher.ok();
    }

    pub fn let_go() {
        if let Some(mut watcher) = WATCHER.lock().unwrap().take() {
            _ = watcher.kill();
            _ = watcher.wait();
        }
    }

    pub fn end_all() -> ! {
        // SAFETY: 0 is the group of this process.
        unsafe { kill(0, SIGTERM) };
        std::process::exit(1)
    }

    /// The process with this number.
    pub struct Family(u32);

    impl Family {
        pub fn of(child: &Child) -> Family {
            Family(child.id())
        }

        /// What it started before keeps its priority. On Linux only the first
        /// thread gets the new one: that is where cargo starts all others.
        pub fn lower(&self) {
            // SAFETY: it changes only how that process is chosen.
            unsafe { setpriority(PRIO_PROCESS, self.0, NICEST) };
        }
    }
}
