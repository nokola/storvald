//! A program whose own code is live (cargo feature `live`): Rinko makes the
//! functions of the project anew as its files are saved, and puts them into
//! the program that runs. TurboDot is compiled once and stays as it is.
//!
//! - The program Rinko builds calls `run`, which waits for the project's code
//!   and calls its `main`, or its tests. `turbodot::start` in that `main` comes
//!   to `start` here, so a project's code is the same with and without the
//!   feature.
//! - Compiled TurboDot runs the project with a state type of its own, `LiveApp`.
//!   A `Program<AppState>` holds the state behind pointers alone, so it is the
//!   same bytes as a `Program<LiveApp>`, and so are the page objects and what a
//!   page gets with every call. Needed so the loop, and all it does in a frame,
//!   is code that rustc made and optimized before the project was there.
//! - Between two frames the loop takes a waiting change in (`between_frames`):
//!   open pages find their handlers anew, are filled again (`Page::show`), and
//!   the program goes on as it was, with its state and its pages.
//! - A panic in the project's code, with the window there, stops that code and
//!   not the program (`code_state`): the picture stays, a box over it says what
//!   happened, and the next change goes on.
//! - A struct whose fields changed is another one in memory: Rinko writes how
//!   the new one is made of the old one, and `convert` does it to the state and
//!   the pages the program holds.
//! - `rinko ask` presses a button, reads the open page or takes its picture, in
//!   the program that runs (`ask`).

mod app;
pub(crate) mod ask;
mod code_state;
mod page_calls;
pub(crate) mod panic_box;
mod values;

#[cfg(test)]
pub(crate) mod tests;

use std::sync::atomic::{AtomicBool, Ordering};

use crate::app::App;
use crate::start_options::StartOptions;
use crate::{NoHooks, Program, Waker};

pub(crate) use app::functions;
pub use app::{AppFunctions, LiveApp};
pub(crate) use code_state::{call_or, is_code_lost, is_code_stopped, note_not_loaded, take_not_loaded};
pub(crate) use page_calls::{call_other_page, call_page_from_app, program_on};
pub use values::convert;
pub(crate) use values::{HeldValue, Place};

/// Rinko sent something since the last look: a change, a test to run, or the
/// ask to end.
static HAS_NEWS: AtomicBool = AtomicBool::new(false);

/// The `main` of the program Rinko builds: runs the functions of the project
/// Rinko asks for, its `main` first of all, and ends the process when Rinko
/// says so.
///
/// WARNING: call it on the program's main thread: the window is made there. One
/// process has one window's loop (winit), so once a window was open, `start`
/// returns an error the next time: to show it again Rinko starts the program
/// again.
pub fn run() -> ! {
    let code: i32 = match rinko_player::connect() {
        Some(player) => player.serve(),
        // A live program that starts itself again starts this one.
        None => rinko_player::run_alone().unwrap_or_else(|| {
            eprintln!("This program has no code of its own. Start it with `rinko run`, in the project's folder.");
            1
        }),
    };
    std::process::exit(code)
}

/// `turbodot::start` for a project whose code is live: hands the program to
/// `start_live`, which is compiled.
///
/// Returns as `turbodot::start` does.
pub fn start<A: App>(options: StartOptions, program: Program<A>) -> Result<(), String> {
    start_live(options, page_calls::live_program(program), AppFunctions::of::<A>)
}

/// Runs `program` in a window until the window closes. `functions`: makes those
/// of the state it really has.
///
/// WARNING: it takes a function, and not what that one returns. The project's
/// code would then call it while it holds the `Program<LiveApp>`, and Rinko
/// would make all that drops one, for a panic in that call: 11,000 functions.
///
/// Returns as `turbodot::start` does.
pub fn start_live(options: StartOptions, program: Program<LiveApp>, functions: fn() -> AppFunctions) -> Result<(), String> {
    app::set_functions(Some(functions()));
    let _until_it_closes: InWindow = InWindow;
    if let Some(player) = rinko_player::connect() {
        let waker: Waker = program.waker();
        code_state::let_code_run();
        code_state::wake_with(waker.clone());
        // The first frame looks too: a change may have come since `main` began.
        HAS_NEWS.store(true, Ordering::Release);
        player.on_waiting(move || {
            HAS_NEWS.store(true, Ordering::Release);
            waker.wake();
        });
    }
    crate::start_with_hooks(options, program, NoHooks)
}

/// A program is in its window for as long as this is there.
///
/// Needed for a panic in TurboDot itself, which leaves `start_live` too: `run`
/// catches it, and the next function Rinko asks for finds no window's state.
struct InWindow;

impl Drop for InWindow {
    fn drop(&mut self) {
        code_state::let_panics_go_on();
        app::set_functions(None);
    }
}

/// Runs `work` as if no window was open.
///
/// Needed for the project's tests, which run between two frames: each has a
/// program of its own, and a panic must fail the test and not stop the window's
/// code.
fn outside_the_window<R>(work: impl FnOnce() -> R) -> R {
    app::with_no_functions(|| code_state::with_panics_going_on(work))
}

/// `program` when its code is live. `None` for one with a state of its own: a
/// loop somebody started with hooks (`start_with_hooks`).
pub(crate) fn live_of<A: App>(program: &mut Program<A>) -> Option<&mut Program<LiveApp>> {
    (program as &mut dyn std::any::Any).downcast_mut()
}

/// What the loop does between two frames, when no function of the project
/// runs: takes a waiting change in, and shows what a panic said.
///
/// With nothing new it is two looks at a flag.
///
/// Returns true when Rinko asks the program to end.
pub(crate) fn between_frames(program: &mut Program<LiveApp>) -> bool {
    let has_news: bool = HAS_NEWS.load(Ordering::Relaxed) && HAS_NEWS.swap(false, Ordering::AcqRel);
    let mut shall_quit: bool = false;
    if has_news && let Some(player) = rinko_player::connect() {
        shall_quit = values::take_change(program, || player.apply_waiting());
    }
    if let Some(panic) = code_state::take_panic() {
        program.show_panic(&panic);
    }
    shall_quit
}
