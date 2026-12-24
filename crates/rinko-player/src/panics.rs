//! Says what live code panicked about, and where.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::message::Panic;
use crate::{calls, helpers};

/// What stands for a panic that says nothing.
pub const NO_TEXT: &str = "a panic without a text";

type Hook = Box<dyn Fn(&PanicHookInfo<'_>) + Sync + Send + 'static>;

/// The hook that was there before ours: std's own, which prints.
static FIRST_HOOK: OnceLock<Hook> = OnceLock::new();

/// The hook the program set. Ours stays in std's place for it, and calls it.
static PROGRAMS_HOOK: Mutex<Option<Arc<Hook>>> = Mutex::new(None);

thread_local! {
    /// Whether this thread is in `caught_quietly`.
    static IS_QUIET: Cell<bool> = const { Cell::new(false) };
    static CAUGHT: RefCell<Option<Panic>> = const { RefCell::new(None) };
    /// The last panic of this thread that was reported (`last_panic`).
    static LAST: RefCell<Option<Panic>> = const { RefCell::new(None) };
}

/// Calls `report` for every panic from now on. The program's own hook still
/// runs.
pub fn watch(report: impl Fn(Panic) + Sync + Send + 'static) {
    FIRST_HOOK.get_or_init(panic::take_hook);
    panic::set_hook(Box::new(move |info| {
        let panic: Panic = described(info);
        if IS_QUIET.get() {
            // One that follows from another says less.
            CAUGHT.with_borrow_mut(|caught| _ = caught.get_or_insert(panic));
            return;
        }
        LAST.set(Some(panic.clone()));
        report(panic);
        let hook: Option<Arc<Hook>> = programs_hook().clone();
        match hook {
            Some(hook) => hook(info),
            None => call_first_hook(info),
        }
    }));
}

/// What the last panic of this thread said, once: the next call returns `None`.
///
/// Needed so a program with a window can show it there, after it caught it:
/// what it threw has no place in the code and no calls.
///
/// `None` also when `connect` found no Rinko.
pub fn last_panic() -> Option<Panic> {
    LAST.take()
}

/// The panic that threw this on this thread.
pub fn of_payload(payload: Box<dyn Any + Send>) -> Panic {
    let text: Option<&str> = payload.downcast_ref::<String>().map(String::as_str).or_else(|| payload.downcast_ref::<&str>().copied());
    let message: String = text.unwrap_or(NO_TEXT).to_owned();
    // Another one, where the thread went on with what it had caught.
    let last: Option<Panic> = LAST.take().filter(|last| last.message == message);
    // Dropping it could panic again.
    std::mem::forget(payload);
    last.unwrap_or_else(|| Panic { message, ..Panic::default() })
}

fn programs_hook() -> MutexGuard<'static, Option<Arc<Hook>>> {
    PROGRAMS_HOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn call_first_hook(info: &PanicHookInfo<'_>) {
    if let Some(hook) = FIRST_HOOK.get() {
        hook(info);
    }
}

/// `std::panic::set_hook` for live code. Std's own would take ours away.
pub fn rinko_set_hook(hook: Hook) {
    *programs_hook() = Some(Arc::new(hook));
}

/// `std::panic::take_hook` for live code.
pub fn rinko_take_hook() -> Hook {
    match programs_hook().take() {
        Some(hook) => Box::new(move |info| hook(info)),
        None => Box::new(call_first_hook),
    }
}

/// Runs `what`. When it panics: what it said, and no hook hears of it.
pub fn caught_quietly(what: impl FnOnce()) -> Result<(), Panic> {
    IS_QUIET.set(true);
    CAUGHT.set(None);
    let ended = panic::catch_unwind(AssertUnwindSafe(what));
    IS_QUIET.set(false);
    ended.map_err(|_| CAUGHT.take().unwrap_or_default())
}

fn described(info: &PanicHookInfo<'_>) -> Panic {
    let message: String = info.payload_as_str().unwrap_or(NO_TEXT).to_owned();
    let calls: Vec<(String, String, u32)> = calls::live_calls();
    let place: Option<(String, u32)> = info.location().map(|location| (location.file().to_owned(), location.line()));
    let (file, line) = match (place, calls.first()) {
        (Some((file, _)), Some((_, live_file, line))) if helpers::is_helper(&file) => (live_file.clone(), *line),
        (place, _) => place.unwrap_or_default(),
    };
    Panic { message, file, line, calls }
}
