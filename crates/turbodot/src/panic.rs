//! What a panic does: the one sanctioned catch (`catch_panic`) and the
//! hook that records every other panic and ends the process.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set by wgpu's device-lost callback when the driver loses the device
/// (reason `Unknown`: a GPU hang recovery, a driver reset), never by our
/// own `destroy`. Read by the panic hook so a Play report of the crash that
/// follows says so.
static GPU_DEVICE_LOST: AtomicBool = AtomicBool::new(false);

/// Notes that the GPU driver lost the device, for the abort message of a
/// crash that follows.
///
/// Needed so a store's crash report of that crash says the device was
/// lost: the stack alone does not show it.
pub fn note_gpu_device_lost() {
    GPU_DEVICE_LOST.store(true, Ordering::SeqCst);
}

// How many `catch_panic` calls are live on this thread. Needed so the
// panic hook knows whether someone will catch this panic (the GPU
// refusal fallback) or nobody will — in which case it must abort the
// process itself: on Android an uncaught unwind only kills the event-loop
// thread, the activity closes and the process lingers (USER SAW: the
// launcher, no crash dialog, no tombstone — panic-test 2026-08-30).
thread_local! {
    static CATCHING: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `catch_unwind` that the panic hook knows about: a panic inside `f`
/// is logged and returned as `Err`, never aborts. The ONLY sanctioned
/// catch — the GPU start (wgpu-hal panics when Android refuses the
/// window), every JNI boundary (`android::jni`, both directions: an
/// unwind into Java would abort the process) and what a screen reader is
/// told (`access_kit`: AccessKit panics at a wrong tree).
pub fn catch_panic<T>(f: impl FnOnce() -> T) -> Result<T, Box<dyn std::any::Any + Send>> {
    CATCHING.with(|c| c.set(c.get() + 1));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    CATCHING.with(|c| c.set(c.get() - 1));
    result
}

/// The panic policy. Needed because a
/// store crash report shows a stack and nothing else; this hook writes the
/// panic message, its location and a backtrace as `TURBODOT_PANIC` lines to
/// logcat AND to `crash_file`, so the next launch (or an
/// `adb pull`) has what the user saw. Then, unless a `catch_panic` is
/// live on this thread, it ABORTS: the OS writes a tombstone whose `pc`
/// offsets symbolize against the app's unstripped `.so`
/// (the Play Console path), and the process does not linger. Limit: the
/// backtrace in crash.txt is `<unknown>` frames on a stripped `.so` — the
/// tombstone is the symbolizable record, crash.txt carries the message and
/// the source location. On Android the tombstone also carries the panic's
/// thread, location and message as its abort message, which the Play
/// Console shows as "Abort message" beside the stack (`set_abort_message`).
pub fn install_panic_hook(crash_file: PathBuf) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let report = format!("TURBODOT_PANIC {info}\nTURBODOT_PANIC backtrace:\n{backtrace}");
        for line in report.lines() {
            log::error!("{line}");
        }
        let _ = std::fs::write(&crash_file, &report);
        default_hook(info);
        if CATCHING.with(|c| c.get()) == 0 {
            log::error!("TURBODOT_PANIC uncaught: aborting for a tombstone");
            let thread = std::thread::current();
            let lost: &str = if GPU_DEVICE_LOST.load(Ordering::SeqCst) { "GPU device lost; " } else { "" };
            set_abort_message(&format!("{lost}thread '{}' {info}", thread.name().unwrap_or("unnamed")));
            std::process::abort();
        }
    }));
}

/// Has every panic of this program leave its note in `crash_file`: when, the
/// message, its place in the code and the way there. The panic then goes on as
/// it would: one of the main thread ends the program, one of another thread
/// that thread alone.
///
/// Needed on a PC, where a window's program has no console to print it on: the
/// window was gone, and nothing said why. `turbodot::start` calls it with
/// `crash.txt` in the program's data folder; `turbodot::take_crash_note` reads
/// it at the next start.
///
/// A panic that is caught (`catch_panic`) leaves none.
#[cfg(not(target_os = "android"))]
pub(crate) fn note_panics(crash_file: PathBuf) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if CATCHING.with(|c| c.get()) == 0 {
            let thread = std::thread::current();
            let lost: &str = if GPU_DEVICE_LOST.load(Ordering::SeqCst) { "The GPU's driver had lost the device.\n" } else { "" };
            let report: String = format!("{}, thread '{}'\n{lost}{info}\n\n{}", crate::notes_on_disk::now_in_words(), thread.name().unwrap_or("unnamed"), std::backtrace::Backtrace::force_capture());
            let _ = std::fs::write(&crash_file, report);
        }
        default_hook(info);
    }));
}

/// Hands `message` to the tombstone the coming abort writes (bionic's
/// `android_set_abort_message`, API 21+).
///
/// Needed because a Play crash report of a Rust panic is otherwise a bare
/// stack: a Redmi Note 13 crash showed an `unwrap` in EGL's
/// make-current but not its `BadAccess`, which had to be repeated on a
/// phone at hand to read.
///
/// Limit: bionic keeps only the first message of a process, and NULs
/// would end it early, so they are dropped. Nothing off Android.
fn set_abort_message(message: &str) {
    #[cfg(target_os = "android")]
    {
        unsafe extern "C" {
            fn android_set_abort_message(msg: *const std::ffi::c_char);
        }
        let text: String = message.chars().filter(|c| *c != '\0').take(2000).collect();
        if let Ok(text) = std::ffi::CString::new(text) {
            // SAFETY: a valid NUL-terminated string, copied by bionic
            // before this returns.
            unsafe { android_set_abort_message(text.as_ptr()) };
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = message;
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;
    use std::path::Path;

    /// The variable that has this test, started again as a program of its own,
    /// panic: a hook is the whole program's, and would hear the other tests.
    const PANICS_INTO: &str = "TURBODOT_TEST_PANICS_INTO";

    /// Red when a crash leaves no note, or one that does not say what and
    /// where; and when a panic that is caught leaves one.
    #[test]
    fn a_crash_leaves_its_note() {
        if let Some(file) = std::env::var_os(PANICS_INTO).map(PathBuf::from) {
            note_panics(file.clone());
            assert!(catch_panic(|| panic!("a driver said no")).is_err());
            assert!(!file.exists(), "nothing ended");
            let fell = std::thread::Builder::new().name("boss".to_string()).spawn(|| panic!("the boss fell off the map")).expect("a thread");
            assert!(fell.join().is_err());
            return;
        }
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_panic_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file: PathBuf = folder.join("crash.txt");
        let run = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "panic::tests::a_crash_leaves_its_note"]).env(PANICS_INTO, &file).output().expect("the test starts again");
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stdout));
        let note: String = std::fs::read_to_string(&file).expect("its note");
        let place: &str = if cfg!(windows) { "src\\panic.rs:" } else { "src/panic.rs:" };
        assert!(["thread 'boss'", "the boss fell off the map", place].iter().all(|part| note.contains(part)), "{note}");
        let _ = std::fs::remove_dir_all::<&Path>(&folder);
    }
}
