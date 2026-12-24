//! Whether the project's code may be called now, and what a panic in it said.
//!
//! Needed so a mistake in the project does not end the program: the person
//! sees what it said, saves a fix, and goes on where they were.

use std::any::Any;
use std::cell::{Cell, RefCell};

use rinko_player::Panic;

use crate::Waker;
use crate::pages::PageId;
use crate::panic::catch_panic;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CodeState {
    /// No window shows the program, or no Rinko started it, so no fix can come:
    /// a panic goes on its way, as in any other program.
    PanicsGoOn,
    /// It is called, and a panic in it is caught.
    Runs,
    /// It panicked. It is not called until the next change is in.
    Stopped,
    /// A change lost a value of the project's (`live::convert`). It is never
    /// called again: it would read what is no longer there.
    Lost,
}

thread_local! {
    static STATE: Cell<CodeState> = const { Cell::new(CodeState::PanicsGoOn) };
    /// What the panic said that no box shows yet.
    static PANIC: RefCell<Option<Panic>> = const { RefCell::new(None) };
    /// Has the loop draw a frame, for that box.
    static WAKER: RefCell<Option<Waker>> = const { RefCell::new(None) };
    /// Pages whose `Page::loaded` did not run to its end.
    static NOT_LOADED: RefCell<Vec<PageId>> = const { RefCell::new(Vec::new()) };
}

/// Calls the project's code, and returns what `call` returned. `instead` when
/// it panicked, and, with no call, from a panic until the next change is in.
pub(crate) fn call_or<R>(instead: R, call: impl FnOnce() -> R) -> R {
    let mut call = Some(call);
    let mut result: Option<R> = None;
    call_project_code(&mut || result = call.take().map(|call| call()));
    result.unwrap_or(instead)
}

/// `call_or`, for a function of any kind.
///
/// Needed apart from it so this one is compiled once, and Rinko makes none of
/// what it needs (`catch_unwind`, a `thread_local!`) from its source.
fn call_project_code(call: &mut dyn FnMut()) {
    match STATE.get() {
        CodeState::PanicsGoOn => call(),
        CodeState::Runs => stop_at_panic(call),
        CodeState::Stopped | CodeState::Lost => {}
    }
}

/// Drops a value of the project's with `drop`. Not left out while its code is
/// stopped: what the value holds would stay for good. One that is lost holds
/// nothing.
pub(super) fn drop_project_value(mut drop: impl FnMut()) {
    match STATE.get() {
        CodeState::PanicsGoOn => drop(),
        CodeState::Runs | CodeState::Stopped => stop_at_panic(&mut drop),
        CodeState::Lost => {}
    }
}

fn stop_at_panic(call: &mut dyn FnMut()) {
    if let Err(said) = catch_panic(call) {
        stop_with(panic_of(&*said));
    }
}

/// From here on the project's code is not called, until the next change is in,
/// and `panic` is shown.
///
/// The first panic counts: a function that called a page through the program
/// goes on after that page panicked, and may panic for want of it.
pub(super) fn stop_with(panic: Panic) {
    if STATE.replace(CodeState::Stopped) != CodeState::Stopped {
        PANIC.set(Some(panic));
    }
    WAKER.with_borrow(|waker| {
        if let Some(waker) = waker {
            waker.wake();
        }
    });
}

/// The panic that was just caught. `said`: what it threw, which has its words
/// alone, for a program Rinko did not start.
pub(super) fn panic_of(said: &(dyn Any + Send)) -> Panic {
    rinko_player::last_panic().unwrap_or_else(|| {
        let words: Option<&str> = said.downcast_ref::<&'static str>().copied().or_else(|| said.downcast_ref::<String>().map(String::as_str));
        Panic { message: words.unwrap_or("It gave no message.").to_string(), ..Panic::default() }
    })
}

/// From here on the project's code is called, and stops at a panic. What an
/// earlier panic said is out of date.
pub(super) fn let_code_run() {
    STATE.set(CodeState::Runs);
    PANIC.take();
}

/// Whether a panic in the project's code stops that code and not the program.
pub(super) fn is_panic_caught() -> bool {
    STATE.get() != CodeState::PanicsGoOn
}

/// From here on a panic goes on its way: no window is there to say it.
pub(super) fn let_panics_go_on() {
    STATE.set(CodeState::PanicsGoOn);
}

/// Runs `work`, in which a panic goes on its way.
pub(super) fn with_panics_going_on<R>(work: impl FnOnce() -> R) -> R {
    let before: CodeState = STATE.replace(CodeState::PanicsGoOn);
    let result: R = work();
    STATE.set(before);
    result
}

/// From here on the project's code is never called again, and `why` is shown.
pub(super) fn stop_for_good(why: Panic) {
    STATE.set(CodeState::Lost);
    PANIC.set(Some(why));
}

/// Whether the project's code panicked and waits for the next change, or is
/// lost.
pub(crate) fn is_code_stopped() -> bool {
    matches!(STATE.get(), CodeState::Stopped | CodeState::Lost)
}

/// Whether no change can have the project's code go on (`stop_for_good`).
pub(crate) fn is_code_lost() -> bool {
    STATE.get() == CodeState::Lost
}

/// A panic wakes the loop with `waker`.
pub(super) fn wake_with(waker: Waker) {
    WAKER.set(Some(waker));
}

/// What a panic said since the last call.
pub(super) fn take_panic() -> Option<Panic> {
    PANIC.take()
}

/// Notes a page that was made while its `Page::loaded` could not run.
pub(crate) fn note_not_loaded(page: PageId) {
    NOT_LOADED.with_borrow_mut(|pages| pages.push(page));
}

/// The pages noted so far (`note_not_loaded`), oldest first.
pub(crate) fn take_not_loaded() -> Vec<PageId> {
    NOT_LOADED.take()
}
