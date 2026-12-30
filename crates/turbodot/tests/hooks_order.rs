//! The loop calls an app's hooks at their moments in a frame
//! (`turbodot::hooks::Hooks`): `started` once, when the program is made;
//! each touch sample to the hooks before the pages get it, then the
//! program's input answered; then the OS's events; then the hooks'
//! word on the loop's sleep. And the loop's own sleep rule: awake under
//! a finger and a moment after an input. No window and no GPU: the
//! frame takes its input and draws nothing.
//!
//! Needed because the hooks are an app's only door to the loop: a hook
//! called later in the frame than its moment would answer a page's ask
//! before the input that made it, or a fixture would see a sample after
//! the page acted on it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use turbodot::android::{PlatformEvent, PlatformTouch};
use turbodot::device::Device;
use turbodot::gogo::{Phase, Tool};
use turbodot::hooks::{Cx, GpuStartCx, GpuStartHooks, Hooks};
use turbodot::start_options::StartOptions;
use turbodot::{App, AppHost, FileOnlyPage, Loop, NoHooks, Program};
use gogo_ui::PointPx;

/// The loop's own test page (`tests/loop_page/`), built and checked in.
#[allow(dead_code, unused_imports, clippy::all)]
mod ui {
    include!("loop_page/built.rs");
}

/// A program that shows the loop's test page, with no app state.
fn test_program() -> Program<()> {
    Program::new(&ui::BUILT, (), FileOnlyPage::new(&ui::loop_test_page::PAGE)).expect("the test page can be shown")
}

/// A phone with a touch log: the loop takes the samples a test sets at a
/// frame's start, as it takes an Android phone's.
#[derive(Default)]
struct Phone {
    touch_samples: Mutex<Vec<PlatformTouch>>,
}

impl turbodot::DeviceFacts for Phone {
    fn local_date(&self) -> turbodot::LocalDate {
        turbodot::LocalDate { year: 2026, month: 12, day: 6 }
    }
}

impl Device for Phone {
    fn name(&self) -> &'static str {
        "test phone"
    }

    fn data_dir(&self) -> PathBuf {
        std::env::temp_dir()
    }

    fn select_image(&self) {}

    fn capture_camera(&self) {}

    fn save_image_to_gallery(&self, _file_name: &str, _mime_type: &str, _album: &str, _bytes: &[u8]) {}

    fn save_image_to_chosen_place(&self, _file_name: &str, _mime_type: &str, _bytes: &[u8]) {}

    fn has_touch_log(&self) -> bool {
        true
    }

    fn take_touch_samples(&self, into: &mut Vec<PlatformTouch>) {
        into.append(&mut self.touch_samples.lock().unwrap());
    }
}

/// A GPU start that builds nothing: this test starts no GPU.
struct NoGpuParts;

impl GpuStartHooks for NoGpuParts {
    type Parts = ();

    fn build_parts(&mut self, _gpu: &GpuStartCx<'_>) {}
}

/// Hooks that write down each call, in order, into a list the test
/// keeps (the loop owns the hooks).
struct Recording(Arc<Mutex<Vec<String>>>);

impl Recording {
    fn note(&self, call: String) {
        self.0.lock().unwrap().push(call);
    }
}

impl Hooks<()> for Recording {
    type GpuStart = NoGpuParts;

    fn gpu_start(&mut self) -> NoGpuParts {
        self.note("gpu_start".to_string());
        NoGpuParts
    }

    fn started(&mut self, _cx: &mut Cx<'_, ()>) {
        self.note("started".to_string());
    }

    fn platform_events(&mut self, _cx: &mut Cx<'_, ()>, events: &[PlatformEvent]) {
        self.note(format!("platform_events {}", events.len()));
    }

    fn touch_sample(&mut self, sample: &PlatformTouch) {
        self.note(format!("touch_sample {:?}", sample.phase));
    }

    fn after_program_input(&mut self, _cx: &mut Cx<'_, ()>) {
        self.note("after_program_input".to_string());
    }

    fn needs_frames(&self, _program: &Program<()>) -> bool {
        self.note("needs_frames".to_string());
        false
    }
}

#[test]
fn a_frame_calls_the_hooks_at_their_moments() {
    let phone: Arc<Phone> = Arc::new(Phone::default());
    let calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    // No earlier run to hear: this test draws no frame, and such a run
    // is handed only after the second.
    let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
    let mut app: Loop<(), Recording> = Loop::new(phone.clone(), options, test_program(), Recording(calls.clone()));
    assert_eq!(*calls.lock().unwrap(), ["started"], "made: the program is there, nothing else ran");

    let sample = |phase: Phase, time_secs: f64| PlatformTouch { phase, finger: 0, window_px: PointPx::new(100.0, 300.0), time_secs, pressure: 0.5, tool: Tool::Finger };
    *phone.touch_samples.lock().unwrap() = vec![sample(Phase::Down, 9.000), sample(Phase::Up, 9.004)];
    calls.lock().unwrap().clear();
    app.debug_redraw();
    // With no GPU the frame's own hooks are not called.
    let expected: [&str; 6] = ["touch_sample Down", "after_program_input", "touch_sample Up", "after_program_input", "platform_events 0", "needs_frames"];
    assert_eq!(*calls.lock().unwrap(), expected);
}

/// The loop draws on while a finger is down, however long, and for a
/// moment after its lift; then it waits for the OS's next event.
///
/// Needed because a loop that slept under a finger held still stopped
/// drawing what the finger held (a button's repeat, a picture under a
/// drag), and one that slept right at an input drew what the input
/// changed only at the next one.
#[test]
fn the_loop_stays_awake_under_a_finger_and_a_moment_after_its_lift() {
    let phone: Arc<Phone> = Arc::new(Phone::default());
    let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
    let mut app: Loop<(), Recording> = Loop::new(phone.clone(), options, test_program(), Recording(Arc::new(Mutex::new(Vec::new()))));
    let moment = std::time::Duration::from_millis(120); // over the 50 ms frames keep coming after an input
    app.debug_redraw();
    assert!(app.debug_is_waiting(), "nothing moves and nobody touches the screen: the loop waits");

    let sample = |phase: Phase, time_secs: f64| PlatformTouch { phase, finger: 0, window_px: PointPx::new(100.0, 300.0), time_secs, pressure: 0.5, tool: Tool::Finger };
    *phone.touch_samples.lock().unwrap() = vec![sample(Phase::Down, 9.000)];
    app.debug_redraw();
    assert!(!app.debug_is_waiting(), "a finger came down");
    std::thread::sleep(moment);
    app.debug_redraw();
    assert!(!app.debug_is_waiting(), "the finger is still down, with no sample since");

    *phone.touch_samples.lock().unwrap() = vec![sample(Phase::Up, 9.200)];
    app.debug_redraw();
    assert!(!app.debug_is_waiting(), "frames keep coming a moment after the lift");
    std::thread::sleep(moment);
    app.debug_redraw();
    assert!(app.debug_is_waiting(), "the moment is over and no finger is down");
}

/// The loop does not wait before its second frame while it hears
/// earlier runs: an answer an earlier run left (a save that ended after
/// Android closed the app) and a shared photo are handed then.
///
/// Needed because a loop that waits first would hand them only at the
/// user's next touch.
#[test]
fn the_loop_waits_only_after_it_handed_an_earlier_runs_answers() {
    let calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let mut app: Loop<(), Recording> = Loop::new(Arc::new(Phone::default()), StartOptions::default(), test_program(), Recording(calls.clone()));
    app.debug_redraw();
    assert!(!app.debug_is_waiting(), "no frame drawn yet: the loop must not wait");
}

/// A program's state with work a test hands it: frames it needs, and
/// pieces of idle work.
#[derive(Default)]
struct Work {
    /// True while the state has work that needs frames.
    is_busy: Arc<AtomicBool>,
    /// Pieces of idle work left.
    idle_pieces_left: Arc<AtomicU32>,
}

impl App for Work {
    fn needs_frames(host: &AppHost<'_, Work>) -> bool {
        host.app.is_busy.load(Ordering::Relaxed)
    }

    fn idle_work(host: &mut AppHost<'_, Work>) -> bool {
        let left: u32 = host.app.idle_pieces_left.load(Ordering::Relaxed);
        if left == 0 {
            return false;
        }
        host.app.idle_pieces_left.store(left - 1, Ordering::Relaxed);
        true
    }
}

/// The loop's test page over a `Work` state, with no hooks.
fn work_loop(work: Work) -> Loop<Work, NoHooks> {
    let program: Program<Work> = Program::new(&ui::BUILT, work, FileOnlyPage::new(&ui::loop_test_page::PAGE)).expect("the test page can be shown");
    let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
    Loop::new(Arc::new(Phone::default()), options, program, NoHooks)
}

/// The loop asks the program's state for frames at the moment it decides
/// to wait (`App::needs_frames`), not at the frame's start.
///
/// Needed because a page's frame runs after the state's: work a page
/// starts for the state there was one frame late in the state's answer,
/// and the loop went to sleep over it.
#[test]
fn the_loop_asks_the_state_for_frames_when_it_decides_to_wait() {
    let is_busy: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let mut app: Loop<Work, NoHooks> = work_loop(Work { is_busy: is_busy.clone(), ..Work::default() });
    app.debug_redraw();
    assert!(app.debug_is_waiting(), "the state has no work: the loop waits");

    is_busy.store(true, Ordering::Relaxed);
    app.debug_redraw();
    assert!(!app.debug_is_waiting(), "the state has work since its frame: the loop draws on");

    is_busy.store(false, Ordering::Relaxed);
    app.debug_redraw();
    assert!(app.debug_is_waiting(), "the work is done");
}

/// A PC's waiting loop does the state's idle work, a piece each time it
/// wakes for one, until none is left; then it wakes for nothing but the
/// OS's next event.
///
/// Needed because only Android's wait did that work: on a PC an undo
/// history stayed uncompressed however long the window sat still.
#[test]
fn a_waiting_pc_loop_does_the_states_idle_work_a_piece_at_a_time() {
    let pieces_left: Arc<AtomicU32> = Arc::new(AtomicU32::new(3));
    let mut app: Loop<Work, NoHooks> = work_loop(Work { idle_pieces_left: pieces_left.clone(), ..Work::default() });
    app.debug_redraw();
    assert!(app.debug_is_waiting());
    assert_eq!(pieces_left.load(Ordering::Relaxed), 2, "the first piece, as the loop goes to wait");
    assert!(app.debug_is_idle_piece_due(), "more is left: the loop wakes for the next piece");

    assert!(app.debug_wait_time_reached(), "a piece, no frame");
    assert_eq!(pieces_left.load(Ordering::Relaxed), 1);
    assert!(app.debug_wait_time_reached());
    assert_eq!(pieces_left.load(Ordering::Relaxed), 0);
    assert!(app.debug_is_idle_piece_due(), "the state said more is left: one more ask");
    assert!(app.debug_wait_time_reached(), "the ask that finds none left");
    assert!(!app.debug_is_idle_piece_due(), "none left: the loop waits for the OS alone");
    assert!(app.debug_is_waiting());
    assert!(!app.debug_wait_time_reached(), "no piece is due: a time that comes now is a frame's");
}

/// A loop that draws on does no idle work.
#[test]
fn a_loop_that_draws_on_does_no_idle_work() {
    let pieces_left: Arc<AtomicU32> = Arc::new(AtomicU32::new(3));
    let is_busy: Arc<AtomicBool> = Arc::new(AtomicBool::new(true));
    let mut app: Loop<Work, NoHooks> = work_loop(Work { is_busy, idle_pieces_left: pieces_left.clone() });
    app.debug_redraw();
    assert!(!app.debug_is_waiting());
    assert!(!app.debug_is_idle_piece_due());
    assert_eq!(pieces_left.load(Ordering::Relaxed), 3);
}

/// A program's state that counts, in its own frame, the live pages of one
/// type it reaches.
#[derive(Default)]
struct Counting {
    /// How many pages the last frame reached; `u32::MAX` before the first.
    reached: Arc<AtomicU32>,
}

impl App for Counting {
    fn frame(host: &mut AppHost<'_, Counting>, _dt_sec: f32) {
        let reached: usize = host.with_every_page(|_: &mut FileOnlyPage, _| ());
        host.app.reached.store(reached as u32, Ordering::Relaxed);
    }
}

/// A program's state reaches every live page of a type in its own frame
/// (`AppHost::with_every_page`), not one of them alone.
///
/// Red when state that hands a page what another page noted for it, as
/// Storvald hands a project's page what its tree heard, reaches no page: a
/// press in the tree does nothing.
#[test]
fn a_programs_state_reaches_every_page_of_a_type_in_its_frame() {
    let reached: Arc<AtomicU32> = Arc::new(AtomicU32::new(u32::MAX));
    let mut program: Program<Counting> = Program::new(&ui::BUILT, Counting { reached: reached.clone() }, FileOnlyPage::new(&ui::loop_test_page::PAGE)).expect("the test page can be shown");
    program.frame(gogo_ui::SizeEpx::new(400.0, 300.0), 1.0 / 60.0);
    assert_eq!(reached.load(Ordering::Relaxed), 1, "the one page that is live");
}
