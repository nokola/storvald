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
//! - The hooks of `turbodot::start_with_hooks` are held the same way
//!   (`LiveHooks`), and a function of `Program<AppState>` that the project calls
//!   itself does its work in the compiled one (`door!`).
//! - Between two frames the loop takes a waiting change in (`between_frames`):
//!   open pages find their handlers anew, are filled again (`Page::show`), and
//!   the program goes on as it was, with its state and its pages. A page whose
//!   file changed is the new build's, with what was typed, scrolled and picked
//!   in it (`Program::show_built_page`).
//! - A page also shows what is typed in its file before anybody saves it: Rinko
//!   hands the text on, and no build runs for it (`Program::take_texts`).
//! - Its pages follow their `.gogo` files, also where the project's code asks
//!   for none (`Program::follow_page_files_unless_followed`): `rinko ask at`
//!   names the line that wrote a box.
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
mod hooks;
mod own_loop;
mod page_calls;
pub(crate) mod panic_box;
mod values;

#[cfg(test)]
pub(crate) mod tests;

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::app::App;
use crate::hooks::Hooks;
use crate::start_options::StartOptions;
use crate::{Program, Waker};

pub(crate) use app::{CallIn, functions};
pub use app::{AppFunctions, LiveApp};
pub(crate) use code_state::{call_or, is_code_lost, is_code_stopped, note_not_loaded, take_not_loaded};
pub use hooks::LiveHooks;
pub use own_loop::Loop;
pub(crate) use page_calls::{call_other_page, call_page_from_app, call_page_from_program, carry_out, drop_own_parts, live_program_mut, live_program_ref, program_on};
pub use values::convert;
pub(crate) use values::{HeldValue, Place};

/// Rinko sent something since the last look: a change, a test to run, or the
/// ask to end.
static HAS_NEWS: AtomicBool = AtomicBool::new(false);

/// Rinko holds the project's code and puts each change into this program.
static IS_CODE_LIVE: AtomicBool = AtomicBool::new(false);

/// True when a save of the project's Rust code shows in this program: Rinko
/// started it and hands it each change.
///
/// Needed by the title of the program's own window (`own_window_title`), which
/// says "Hot reload: On" then.
pub(crate) fn is_code_live() -> bool {
    IS_CODE_LIVE.load(Ordering::Relaxed)
}

/// The project's folder, in which Rinko starts the program. Empty when Rinko did
/// not start it.
static PROJECT_FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Notes it, the first time: the project's code may go to work in another one.
fn note_project_folder() {
    PROJECT_FOLDER.get_or_init(|| std::env::current_dir().unwrap_or_default());
}

pub(crate) fn project_folder() -> &'static Path {
    PROJECT_FOLDER.get().map_or(Path::new(""), PathBuf::as_path)
}

/// The place of `file` in `folder`, as the project writes it: `src/home_page.rs`.
/// `None` for a file that is not in there.
pub(crate) fn place_in(folder: &Path, file: &str) -> Option<String> {
    let with_slashes = |path: &str| path.replace('\\', "/");
    let (file, folder): (String, String) = (with_slashes(file), with_slashes(&folder.to_string_lossy()));
    let folder: &str = folder.trim_end_matches('/');
    let (start, rest): (&str, &str) = file.split_at_checked(folder.len())?;
    // Windows writes one path with letters of another case.
    let is_in_it: bool = !folder.is_empty() && start.eq_ignore_ascii_case(folder);
    rest.strip_prefix('/').filter(|_| is_in_it).map(str::to_string)
}

/// The `main` of the program Rinko builds: runs the functions of the project
/// Rinko asks for, its `main` first of all, and ends the process when Rinko
/// says so.
///
/// WARNING: call it on the program's main thread: the window is made there. One
/// process has one window's loop (winit), so once a window was open, `start`
/// returns an error the next time: to show it again Rinko starts the program
/// again.
pub fn run() -> ! {
    note_project_folder();
    let code: i32 = match rinko_player::connect() {
        Some(player) => {
            IS_CODE_LIVE.store(true, Ordering::Relaxed);
            player.serve()
        }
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
    start_live(options, page_calls::live_program(program), AppFunctions::of::<A>, None)
}

/// `start`, for `turbodot::start_with_hooks`.
pub fn start_with_hooks<A: App>(options: StartOptions, program: Program<A>, hooks: impl Hooks<A>) -> Result<(), String> {
    let hooks: LiveHooks = LiveHooks::of(hooks);
    start_live(options, page_calls::live_program(program), AppFunctions::of::<A>, Some(hooks))
}

/// Runs `program` in a window until the window closes. `functions`: makes those
/// of the state it really has. `hooks`: `None` for a program that is its pages
/// alone.
///
/// WARNING: it takes a function, and not what that one returns. The project's
/// code would then call it while it holds the `Program<LiveApp>`, and Rinko
/// would make all that drops one, for a panic in that call: 11,000 functions.
///
/// Returns as `turbodot::start` does.
pub fn start_live(options: StartOptions, program: Program<LiveApp>, functions: fn() -> AppFunctions, hooks: Option<LiveHooks>) -> Result<(), String> {
    app::set_functions(Some(functions()));
    let _until_it_closes: InWindow = InWindow;
    hear_rinko(&program.waker());
    crate::plain_start::run_in_window(options, program, hooks.unwrap_or_else(LiveHooks::none))
}

/// Has the loop that `waker` wakes take in what Rinko sends, where Rinko started
/// this program. From here on a panic in the project's code stops that code, and
/// not the program.
fn hear_rinko(waker: &Waker) {
    let Some(player) = rinko_player::connect() else { return };
    // Nobody calls `run` where TurboDot itself is live.
    note_project_folder();
    let waker: Waker = waker.clone();
    code_state::let_code_run();
    code_state::wake_with(waker.clone());
    // The first frame looks too: a change may have come since `main` began.
    HAS_NEWS.store(true, Ordering::Release);
    player.on_waiting(move || {
        HAS_NEWS.store(true, Ordering::Release);
        waker.wake_to_look();
    });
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

/// `part` of the loop as what a live program has there, a `Program<LiveApp>` or
/// its `LiveHooks`. `None` in the loop of another program, as TurboDot's own
/// tests make one.
pub(crate) fn live_part<Live: 'static>(part: &mut dyn Any) -> Option<&mut Live> {
    part.downcast_mut()
}

/// Whether Rinko sent something that `between_frames` has not looked at.
pub(crate) fn has_news() -> bool {
    HAS_NEWS.load(Ordering::Relaxed)
}

/// What came of `between_frames`, for the loop.
#[derive(Default)]
pub(crate) struct News {
    /// The pages may look different now.
    pub is_frame_due: bool,
    /// Rinko asks the program to end.
    pub shall_quit: bool,
}

/// What the loop does between two frames, when no function of the project
/// runs: takes a waiting change in, and shows what a panic said.
///
/// With nothing new it is two looks at a flag.
pub(crate) fn between_frames(program: &mut Program<LiveApp>, hooks: &mut LiveHooks) -> News {
    let has_news: bool = has_news() && HAS_NEWS.swap(false, Ordering::AcqRel);
    let mut news: News = News::default();
    if has_news && let Some(player) = rinko_player::connect() {
        // Needed so pages follow files from program's start: `hear_rinko`
        // asks for this first look.
        program.follow_page_files_unless_followed();
        let texts = player.take_texts();
        let has_texts: bool = !texts.is_empty();
        program.take_texts(texts);
        // Neither, when something is only asked (`live::ask`).
        let rinko_player::Applied { has_new_code, shall_quit } = values::take_change(program, hooks, || player.apply_waiting());
        news = News { is_frame_due: has_texts || has_new_code || shall_quit, shall_quit };
    }
    if let Some(panic) = code_state::take_panic() {
        program.show_panic(&panic);
        news.is_frame_due = true;
    }
    news
}
