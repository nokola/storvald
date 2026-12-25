//! The project's state as compiled TurboDot sees it, and its functions.

use std::alloc::Layout;
use std::any::TypeId;
use std::cell::{Cell, UnsafeCell};
use std::marker::{PhantomData, PhantomPinned};

use super::code_state::{call_or, drop_project_value};
use super::page_calls::same_bytes;
use crate::Gpu;
use crate::app::{App, AppHost};
use crate::platform::SharedImage;

/// The project's state, its type not known: what `Program<LiveApp>` holds is
/// the project's own `AppState`.
///
/// WARNING: no value of it is ever made. A `Box<LiveApp>` is a `Box` of the
/// project's state, and each reference to one points at that state.
// Nothing is known of what a reference to it reads and writes (`UnsafeCell`,
// `PhantomPinned`): without them the compiler takes for granted that nothing
// changes behind a `&LiveApp`, and a state with a `Cell` in it breaks that.
#[repr(C)]
pub struct LiveApp {
    _state: UnsafeCell<[u8; 0]>,
    _unknown: PhantomData<(*mut u8, PhantomPinned)>,
}

/// The functions of the project's state: `App`'s, and what TurboDot must know
/// to hold and drop a value of its type.
///
/// Needed as plain functions: `App`'s take no `self`, so nothing else leads
/// from the state to them. Rinko keeps a function's address when it makes the
/// function anew. One the project's `impl App` did not have before is another
/// function than the empty one of the trait, so the table is made again after
/// each change (`read_functions_again`).
#[derive(Clone, Copy)]
pub struct AppFunctions {
    /// Makes this table, as the code of now has it.
    pub(crate) of_now: fn() -> AppFunctions,
    pub(crate) gpu_ready: fn(&mut AppHost<'_, LiveApp>, &Gpu),
    pub(crate) frame: fn(&mut AppHost<'_, LiveApp>, f32),
    pub(crate) needs_frames: fn(&AppHost<'_, LiveApp>) -> bool,
    pub(crate) screen_changed: fn(&mut AppHost<'_, LiveApp>),
    pub(crate) paused: fn(&mut AppHost<'_, LiveApp>),
    pub(crate) resumed: fn(&mut AppHost<'_, LiveApp>),
    pub(crate) quitting: fn(&mut AppHost<'_, LiveApp>),
    pub(crate) focus_lost: fn(&mut AppHost<'_, LiveApp>),
    pub(crate) memory_low: fn(&mut AppHost<'_, LiveApp>),
    pub(crate) image_shared_in: fn(&mut AppHost<'_, LiveApp>, SharedImage),
    pub(crate) idle_work: fn(&mut AppHost<'_, LiveApp>) -> bool,
    /// Drops the state and frees its memory.
    pub(crate) drop_state: fn(*mut LiveApp),
    /// The state's size and alignment, as the code of now has it.
    pub(crate) layout: fn() -> Layout,
    /// The name of the state's type (`std::any::type_name`).
    pub(crate) type_name: fn() -> &'static str,
}

impl AppFunctions {
    /// The functions of `A`.
    pub fn of<A: App>() -> AppFunctions {
        // SAFETY: an `AppHost<A>` and an `AppHost<LiveApp>` are the same bytes,
        // and a reference to one goes to a function the same way.
        unsafe {
            AppFunctions {
                of_now: AppFunctions::of::<A>,
                gpu_ready: same_bytes::<fn(&mut AppHost<'_, A>, &Gpu), _>(A::gpu_ready),
                frame: same_bytes::<fn(&mut AppHost<'_, A>, f32), _>(A::frame),
                needs_frames: same_bytes::<fn(&AppHost<'_, A>) -> bool, _>(A::needs_frames),
                screen_changed: same_bytes::<fn(&mut AppHost<'_, A>), _>(A::screen_changed),
                paused: same_bytes::<fn(&mut AppHost<'_, A>), _>(A::paused),
                resumed: same_bytes::<fn(&mut AppHost<'_, A>), _>(A::resumed),
                quitting: same_bytes::<fn(&mut AppHost<'_, A>), _>(A::quitting),
                focus_lost: same_bytes::<fn(&mut AppHost<'_, A>), _>(A::focus_lost),
                memory_low: same_bytes::<fn(&mut AppHost<'_, A>), _>(A::memory_low),
                image_shared_in: same_bytes::<fn(&mut AppHost<'_, A>, SharedImage), _>(A::image_shared_in),
                idle_work: same_bytes::<fn(&mut AppHost<'_, A>) -> bool, _>(A::idle_work),
                drop_state: drop_state::<A>,
                layout: Layout::new::<A>,
                type_name: std::any::type_name::<A>,
            }
        }
    }
}

/// Drops `state`, a `Box<A>`, and frees its memory.
fn drop_state<A>(state: *mut LiveApp) {
    // SAFETY: the `Box<LiveApp>` it comes from is a `Box<A>`, which frees
    // nothing itself: a `LiveApp` has no size.
    drop(unsafe { Box::from_raw(state.cast::<A>()) });
}

thread_local! {
    /// The functions of the state of the program that runs on this thread.
    static FUNCTIONS: Cell<Option<AppFunctions>> = const { Cell::new(None) };
}

/// The state of the program this thread runs has these functions. `None`: no
/// program runs.
pub(super) fn set_functions(functions: Option<AppFunctions>) {
    FUNCTIONS.set(functions);
}

/// Has the state's functions be the ones the project's code has now, after a
/// change.
pub(super) fn read_functions_again() {
    set_functions(functions().map(|functions| (functions.of_now)()));
}

/// The functions of the state of the program that runs, if one does.
pub(crate) fn functions() -> Option<AppFunctions> {
    FUNCTIONS.get()
}

/// The project calls into compiled TurboDot (`door!`) for as long as this is
/// there: it knows the functions of the state of the program that is called.
///
/// Needed for a program with no window, as a project's test has one: `start_live`
/// tells the functions of one with a window.
pub(crate) struct CallIn {
    /// The functions before the call. `None`: they stayed.
    before: Option<Option<AppFunctions>>,
}

impl CallIn {
    /// A call into a program with the state `A`.
    pub(crate) fn from<A: App>() -> CallIn {
        // `LiveApp` is TurboDot itself: the project's call is on its way.
        let is_projects: bool = TypeId::of::<A>() != TypeId::of::<LiveApp>();
        if is_projects { CallIn::with(AppFunctions::of::<A>()) } else { CallIn { before: None } }
    }

    pub(super) fn with(functions: AppFunctions) -> CallIn {
        CallIn { before: Some(FUNCTIONS.replace(Some(functions))) }
    }
}

impl Drop for CallIn {
    fn drop(&mut self) {
        if let Some(before) = self.before {
            FUNCTIONS.set(before);
        }
    }
}

/// Runs `work` as on a thread that runs no program.
///
/// Needed while a program is made: a panic in there drops its half-made state,
/// which must not go to the functions of another program's.
pub(super) fn with_no_functions<R>(work: impl FnOnce() -> R) -> R {
    struct PutBack(Option<AppFunctions>);
    impl Drop for PutBack {
        fn drop(&mut self) {
            FUNCTIONS.set(self.0);
        }
    }
    let _before: PutBack = PutBack(FUNCTIONS.take());
    work()
}

/// Calls one of the state's functions, or returns `instead`.
fn call<R>(instead: R, call: impl FnOnce(&AppFunctions) -> R) -> R {
    match functions() {
        Some(functions) => call_or(instead, || call(&functions)),
        None => instead,
    }
}

impl App for LiveApp {
    fn gpu_ready(host: &mut AppHost<'_, LiveApp>, gpu: &Gpu) {
        call((), |functions| (functions.gpu_ready)(host, gpu));
    }

    fn frame(host: &mut AppHost<'_, LiveApp>, dt_sec: f32) {
        call((), |functions| (functions.frame)(host, dt_sec));
    }

    fn needs_frames(host: &AppHost<'_, LiveApp>) -> bool {
        call(false, |functions| (functions.needs_frames)(host))
    }

    fn screen_changed(host: &mut AppHost<'_, LiveApp>) {
        call((), |functions| (functions.screen_changed)(host));
    }

    fn paused(host: &mut AppHost<'_, LiveApp>) {
        call((), |functions| (functions.paused)(host));
    }

    fn resumed(host: &mut AppHost<'_, LiveApp>) {
        call((), |functions| (functions.resumed)(host));
    }

    fn quitting(host: &mut AppHost<'_, LiveApp>) {
        call((), |functions| (functions.quitting)(host));
    }

    fn focus_lost(host: &mut AppHost<'_, LiveApp>) {
        call((), |functions| (functions.focus_lost)(host));
    }

    fn memory_low(host: &mut AppHost<'_, LiveApp>) {
        call((), |functions| (functions.memory_low)(host));
    }

    fn image_shared_in(host: &mut AppHost<'_, LiveApp>, image: SharedImage) {
        call((), |functions| (functions.image_shared_in)(host, image));
    }

    fn idle_work(host: &mut AppHost<'_, LiveApp>) -> bool {
        call(false, |functions| (functions.idle_work)(host))
    }
}

impl Drop for LiveApp {
    /// Drops the project's state. The `Box` this is in frees nothing after it:
    /// a `LiveApp` has no size.
    fn drop(&mut self) {
        let state: *mut LiveApp = self;
        // No functions: a panic while the program was made. What it holds is
        // not freed, and the panic goes on.
        if let Some(functions) = functions() {
            drop_project_value(|| (functions.drop_state)(state));
        }
    }
}
