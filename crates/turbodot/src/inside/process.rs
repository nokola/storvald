//! The guest's process: started with no console window, and ended with the
//! outer program whatever happens to either.

use std::process::{Child, Command};

/// The process of a guest.
///
/// While no program is connected, the end of the outer program ends it too
/// (Windows). A connected one ends by itself when the connection closes
/// (`outer.rs`), with time to save what its user made.
pub(crate) struct Process {
    child: Child,
    #[cfg(windows)]
    job: job::Job,
}

impl Process {
    /// Starts `command`.
    ///
    /// WARNING: on Windows it takes the place of creation flags `command`
    /// has.
    pub(crate) fn start(mut command: Command) -> std::io::Result<Process> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            /// Windows' own name and number for it: else a program with a
            /// console would open one.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let child: Child = command.spawn()?;
        #[cfg(windows)]
        let job: job::Job = job::Job::around(&child);
        Ok(Process {
            child,
            #[cfg(windows)]
            job,
        })
    }

    pub(crate) fn child_mut(&mut self) -> &mut Child {
        &mut self.child
    }

    /// Whether the OS ends it when this program ends: not while a program is
    /// connected, which hears of that end. Windows alone can.
    pub(crate) fn set_ends_with_us(&self, does: bool) {
        #[cfg(windows)]
        self.job.set_ends_with_us(does);
        let _ = does;
    }

    /// Whether it has ended, and with which code. The inner `None`: a signal
    /// ended it.
    pub(crate) fn exit_code(&mut self) -> Option<Option<i32>> {
        self.child.try_wait().ok().flatten().map(|status| status.code())
    }

    /// Has it end now, and on Windows every program it started. `wait` returns
    /// once it is gone: one that holds much memory takes a second and more.
    pub(crate) fn kill(&mut self) {
        #[cfg(windows)]
        self.job.kill();
        let _ = self.child.kill();
    }

    pub(crate) fn wait(&mut self) {
        let _ = self.child.wait();
        #[cfg(windows)]
        self.job.wait_until_empty();
    }
}

#[cfg(windows)]
mod job {
    //! A job of Windows: a group of processes that are ended together.

    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject, TerminateJobObject};

    /// The job of one guest and every program it starts.
    ///
    /// Needed because Windows lets a program live on when the one that started
    /// it is gone, and because the command that starts a guest may be another
    /// program (`cargo run`).
    pub(super) struct Job(HANDLE);

    impl Job {
        pub(super) fn around(child: &Child) -> Job {
            // SAFETY: a job with no name and no rights of its own; `child` is
            // running or has just ended, its handle open.
            let job: Job = unsafe {
                let job: HANDLE = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE);
                Job(job)
            };
            job.set_ends_with_us(true);
            job
        }

        /// Whether Windows ends the processes when this program ends.
        pub(super) fn set_ends_with_us(&self, does: bool) {
            // SAFETY: the limits are a plain block of numbers, zero but for one
            // flag, read during the call.
            unsafe {
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limits.BasicLimitInformation.LimitFlags = if does { JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE } else { 0 };
                SetInformationJobObject(self.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32);
            }
        }

        pub(super) fn kill(&self) {
            // SAFETY: the job is open.
            unsafe { TerminateJobObject(self.0, 1) };
        }

        /// Waits after `kill` until the last program in it is gone: until then
        /// nobody can write over that program's file.
        pub(super) fn wait_until_empty(&self) {
            const LONGEST: Duration = Duration::from_secs(3);
            let start: Instant = Instant::now();
            while self.count().is_some_and(|count| count > 0) && start.elapsed() < LONGEST {
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        /// How many of its programs run. `None`: Windows does not say.
        fn count(&self) -> Option<u32> {
            // SAFETY: a plain block of numbers, which the call fills.
            unsafe {
                let mut counts: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
                let is_filled: i32 = QueryInformationJobObject(self.0, JobObjectBasicAccountingInformation, (&raw mut counts).cast(), size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32, std::ptr::null_mut());
                (is_filled != 0).then_some(counts.ActiveProcesses)
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: open until here, and closed once.
            unsafe { CloseHandle(self.0) };
        }
    }
}
