//! The notes program inside another one (`turbodot::inside`): this test plays
//! the outer program. It sends the mouse and the keys and reads the picture
//! back. The same program in this process, given the same, says what the
//! picture should be.
//!
//! One test needs no graphics card, and runs with the others. The rest needs
//! one; no window opens but in the tests that say so:
//!
//!     cargo test -p turbodot-example-notes --test inside -- --ignored
#![cfg(not(target_os = "android"))]

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use turbodot::gogo::{Buttons, Key, MOUSE_ID, Mods, MouseCursor, NodeId, Phase, PointEpx, PointPx, PointerSample, PxPerEpx, RectEpx, RectPx, SizeEpx, Tool, Touch, WholeSizePx};
use turbodot::inside::{Guest, GuestPlace};
use turbodot::{Gpu, Picture, Program, Waker, wgpu};
use turbodot_example_notes::AppState;

/// The longest anything may take here: a start of the program, its GPU too.
const LIMIT: Duration = Duration::from_secs(30);

const SIZE: WholeSizePx = WholeSizePx::new(800, 600);

/// The two ways a picture comes: textures both programs have open, and
/// memory. The first is Windows' own.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Textures,
    Memory,
}

const WAYS: [Way; 2] = [Way::Textures, Way::Memory];

/// The program inside, and what an outer program has for it.
struct Inside {
    guest: Guest,
    woken: Receiver<()>,
}

/// The notes program, to be started with its files in this test's folder.
fn notes() -> Command {
    let mut command: Command = Command::new(env!("CARGO_BIN_EXE_notes"));
    for folder in ["LOCALAPPDATA", "XDG_DATA_HOME", "HOME"] {
        command.env(folder, env!("CARGO_TARGET_TMPDIR"));
    }
    command
}

impl Inside {
    fn start(way: Way) -> Inside {
        Inside::start_command(notes(), way)
    }

    fn start_command(command: Command, way: Way) -> Inside {
        let (wake, woken) = mpsc::channel();
        let mut guest: Guest = Guest::start(command, Waker::for_test(move || _ = wake.send(()))).expect("the notes program starts");
        if way == Way::Memory {
            guest.debug_share_through_memory();
        }
        Inside { guest, woken }
    }

    /// As frames of an outer program, until `is_done`.
    fn wait_until(&mut self, gpu: &Gpu, what: &str, is_done: impl Fn(&Guest) -> bool) {
        let start: Instant = Instant::now();
        loop {
            self.guest.update(&gpu.device, &gpu.queue);
            if is_done(&self.guest) {
                return;
            }
            assert!(start.elapsed() < LIMIT, "{what}: not within {LIMIT:?}, it is {:?}", self.guest.place());
            let _ = self.woken.recv_timeout(Duration::from_millis(50));
        }
    }

    /// Its picture, once nothing moves in it and it shows all it was sent.
    fn picture_at_rest(&mut self, gpu: &Gpu) -> Picture {
        self.wait_until(gpu, "at rest", |guest| guest.is_at_rest());
        self.guest.read_picture(&gpu.device, &gpu.queue).expect("a picture")
    }

    /// Moves the mouse to `at`, with no button down.
    fn move_mouse(&mut self, at: PointPx) {
        self.guest.pointer(Phase::Move, &PointerSample { finger: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::NONE, ..PointerSample::at(PointEpx::ZERO) }, at);
    }

    fn click(&mut self, at: PointPx) {
        for (phase, buttons) in [(Phase::Move, Buttons::NONE), (Phase::Down, Buttons::PRIMARY), (Phase::Up, Buttons::NONE)] {
            self.guest.pointer(phase, &PointerSample { finger: MOUSE_ID, tool: Tool::Mouse, buttons, ..PointerSample::at(PointEpx::ZERO) }, at);
        }
    }
}

/// The same program in this process.
struct Here {
    program: Program<AppState>,
    size: SizeEpx,
    px_per_epx: PxPerEpx,
}

impl Here {
    fn new(size: WholeSizePx, px_per_epx: PxPerEpx) -> Here {
        let mut program: Program<AppState> = turbodot_example_notes::program().expect("the pages can be shown");
        program.add_symbol_font();
        program.set_px_per_epx(px_per_epx);
        Here { program, size: size.to_size_px() / px_per_epx, px_per_epx }
    }

    fn let_rest(&mut self) {
        for _ in 0..600 {
            if !self.program.frame(self.size, 1.0 / 60.0) {
                break;
            }
        }
    }

    fn picture_at_rest(&mut self, gpu: &Gpu) -> Picture {
        self.let_rest();
        gpu.draw_program(&mut self.program).expect("a picture")
    }

    /// The middle of the box the page's file names `name`.
    fn middle_of(&self, name: &str) -> PointEpx {
        let node: NodeId = self.program.ui().node(name);
        self.program.ui().layout().expect("laid out").rect(node).center()
    }

    fn click(&mut self, at: PointEpx) {
        self.program.hover(at);
        for (phase, buttons) in [(Phase::Down, Buttons::PRIMARY), (Phase::Up, Buttons::NONE)] {
            self.program.pointer(Touch::mouse(phase, at, 1.0, buttons));
        }
    }

    fn to_px(&self, at: PointEpx) -> PointPx {
        at * self.px_per_epx
    }
}

/// Stops the test, with both pictures in its folder, when they differ.
fn assert_same(inside: &Picture, here: &Picture, what: &str) {
    if inside == here {
        return;
    }
    let folder: PathBuf = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let name: String = what.replace(|letter: char| !letter.is_alphanumeric(), "_");
    inside.save_png(&folder.join(format!("{name}_inside.png"))).unwrap();
    here.save_png(&folder.join(format!("{name}_here.png"))).unwrap();
    let differing: usize = if (inside.width, inside.height) == (here.width, here.height) { inside.pixels.Bytes.as_chunks::<4>().0.iter().zip(here.pixels.Bytes.as_chunks::<4>().0).filter(|(a, b)| a != b).count() } else { usize::MAX };
    panic!("{what}: {} x {} inside, {} x {} here, {differing} pixels differ (both are in {})", inside.width, inside.height, here.width, here.height, folder.display());
}

/// The outer program's graphics card, on Direct3D 12 on Windows as a TurboDot
/// program has it there.
fn gpu() -> Gpu {
    if !cfg!(windows) {
        return Gpu::new().expect("this test needs a GPU adapter");
    }
    let instance: wgpu::Instance = turbodot::gpu_start::instance(Some(wgpu::Backends::DX12), turbodot::gpu_start::GlDebugCalls::On);
    let adapter: wgpu::Adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("this test needs a GPU adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&turbodot::gpu_start::device_descriptor(&adapter, wgpu::Features::empty()))).expect("a device");
    Gpu { instance, adapter, device, queue }
}

/// A note is written in the program inside, with the mouse and the keys: each
/// page it passes looks as the same page does in this process.
#[test]
#[ignore = "needs a GPU adapter: run with --ignored on a machine that has one"]
fn a_program_inside_looks_and_answers_as_it_does_by_itself() {
    let gpu: Gpu = gpu();
    for way in WAYS {
        let mut inside: Inside = Inside::start(way);
        let px_per_epx: PxPerEpx = PxPerEpx(1.25);
        let mut here: Here = Here::new(SIZE, px_per_epx);
        inside.guest.resize(SIZE, px_per_epx);
        assert_same(&inside.picture_at_rest(&gpu), &here.picture_at_rest(&gpu), &format!("{way:?}: the first page"));
        if cfg!(windows) {
            assert_eq!(inside.guest.debug_shares_textures(), way == Way::Textures, "{way:?}");
        }

        let click = |inside: &mut Inside, here: &mut Here, name: &str| {
            let at: PointEpx = here.middle_of(name);
            here.click(at);
            inside.click(here.to_px(at));
            assert_same(&inside.picture_at_rest(&gpu), &here.picture_at_rest(&gpu), &format!("{way:?}: after a click on {name}"));
        };
        click(&mut inside, &mut here, "addNote");
        click(&mut inside, &mut here, "noteText");
        for letter in "Milk".chars() {
            here.program.key(Key::Char(letter), Mods::NONE);
            inside.guest.key(Key::Char(letter), Mods::NONE);
        }
        assert_eq!(inside.guest.cursor(), MouseCursor::Text, "over the field");
        click(&mut inside, &mut here, "saveNote");
        assert_eq!(here.program.app().notes, ["Milk"]);
    }
}

/// Dragged larger, step by step and past what its pictures have room for, and
/// smaller again, the program is drawn for each size.
#[test]
#[ignore = "needs a GPU adapter: run with --ignored on a machine that has one"]
fn a_program_inside_follows_the_size_of_its_box() {
    let gpu: Gpu = gpu();
    for way in WAYS {
        let mut inside: Inside = Inside::start(way);
        for (width, height, px_per_epx) in [(640, 480, 1.0), (651, 480, 1.0), (1700, 900, 1.5), (333, 257, 1.0)] {
            let (size, px_per_epx): (WholeSizePx, PxPerEpx) = (WholeSizePx::new(width, height), PxPerEpx(px_per_epx));
            inside.guest.resize(size, px_per_epx);
            assert_same(&inside.picture_at_rest(&gpu), &Here::new(size, px_per_epx).picture_at_rest(&gpu), &format!("{way:?}: {width} x {height}"));
        }
    }
}

/// A program that is killed takes nothing with it: the outer program sees that
/// it ended and still has its last picture.
#[test]
#[ignore = "needs a GPU adapter: run with --ignored on a machine that has one"]
fn a_program_inside_that_dies_leaves_its_last_picture() {
    let gpu: Gpu = gpu();
    for way in WAYS {
        let mut inside: Inside = Inside::start(way);
        inside.guest.resize(SIZE, PxPerEpx::ONE);
        let last: Picture = inside.picture_at_rest(&gpu);
        // It draws as it dies.
        for x in 0..50 {
            inside.click(PointPx::new(x as f32 * 10.0, 300.0));
        }
        kill(inside.guest.process_id().expect("it said its process id"));
        inside.wait_until(&gpu, "the end", |guest| !guest.is_running());
        inside.click(PointPx::new(10.0, 10.0));
        inside.guest.resize(WholeSizePx::new(100, 100), PxPerEpx::ONE);
        inside.guest.update(&gpu.device, &gpu.queue);
        let kept: Picture = inside.guest.read_picture(&gpu.device, &gpu.queue).expect("the last picture");
        assert_eq!((kept.width, kept.height), (last.width, last.height));
        // And the outer program's GPU goes on.
        Here::new(SIZE, PxPerEpx::ONE).picture_at_rest(&gpu);
    }
}

/// `close` ends it with code 0, and so does the end of its handle; a program
/// that is no TurboDot program only ends.
#[test]
#[ignore = "needs a GPU adapter: run with --ignored on a machine that has one"]
fn a_program_inside_ends_when_it_is_asked_to_and_with_its_handle() {
    let gpu: Gpu = gpu();
    let mut inside: Inside = Inside::start(Way::Textures);
    inside.wait_until(&gpu, "the start", |guest| guest.place() == GuestPlace::Inside);
    inside.guest.close();
    inside.wait_until(&gpu, "the close", |guest| !guest.is_running());
    assert_eq!(inside.guest.place(), GuestPlace::Ended { exit_code: Some(0) });

    let mut inside: Inside = Inside::start(Way::Textures);
    inside.wait_until(&gpu, "the start", |guest| guest.place() == GuestPlace::Inside);
    let process_id: u32 = inside.guest.process_id().expect("it said its process id");
    drop(inside);
    wait_until_ended(process_id);

    // Starts nothing with a window, and ends at once.
    let mut other: Command = Command::new("rustc");
    other.arg("--version").stdout(Stdio::null());
    let mut guest: Guest = Guest::start(other, Waker::for_test(|| {})).expect("rustc is here");
    let start: Instant = Instant::now();
    while guest.is_running() {
        assert!(start.elapsed() < LIMIT);
        guest.update(&gpu.device, &gpu.queue);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(guest.place(), GuestPlace::Ended { exit_code: Some(0) });
    assert!(guest.picture().is_none());
}

/// Out into a window of its own and back, twice, a program goes on where it
/// was: what was typed is there, and it hears the mouse and the keys again.
#[test]
#[ignore = "needs a GPU adapter, and opens a window for a moment"]
fn a_program_inside_goes_to_its_own_window_and_back() {
    let gpu: Gpu = gpu();
    for way in WAYS {
        let mut inside: Inside = Inside::start(way);
        let mut here: Here = Here::new(SIZE, PxPerEpx::ONE);
        inside.guest.resize(SIZE, PxPerEpx::ONE);
        inside.picture_at_rest(&gpu);
        here.picture_at_rest(&gpu);
        for name in ["addNote", "noteText"] {
            let at: PointEpx = here.middle_of(name);
            here.click(at);
            inside.click(here.to_px(at));
            here.picture_at_rest(&gpu);
            // The next press is for the page this one opens.
            inside.picture_at_rest(&gpu);
        }
        for letter in "Milk".chars() {
            for place in [GuestPlace::InOwnWindow, GuestPlace::Inside] {
                match place {
                    GuestPlace::InOwnWindow => inside.guest.detach(),
                    _ => inside.guest.attach(),
                }
                inside.wait_until(&gpu, "the move", |guest| guest.place() == place);
            }
            here.program.key(Key::Char(letter), Mods::NONE);
            inside.guest.key(Key::Char(letter), Mods::NONE);
        }
        here.program.unhover();
        assert_same(&inside.picture_at_rest(&gpu), &here.picture_at_rest(&gpu), &format!("{way:?}: back from its own window"));
        assert_eq!(inside.guest.debug_shares_textures(), cfg!(windows) && way == Way::Textures, "{way:?}");

        // Closed from outside while it is in its own window.
        inside.guest.detach();
        inside.wait_until(&gpu, "the window", |guest| guest.place() == GuestPlace::InOwnWindow);
        inside.guest.close();
        inside.wait_until(&gpu, "the close", |guest| !guest.is_running());
        assert_eq!(inside.guest.place(), GuestPlace::Ended { exit_code: Some(0) });
    }
}

/// A device that draws nothing, for an outer program with no graphics card.
fn no_gpu() -> Gpu {
    let mut options: wgpu::InstanceDescriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    options.backends = wgpu::Backends::NOOP;
    options.backend_options.noop.enable = true;
    let instance: wgpu::Instance = wgpu::Instance::new(options);
    let adapter: wgpu::Adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("it is always there");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device");
    Gpu { instance, adapter, device, queue }
}

/// The notes program on a PC with no graphics card. `None`: there is no screen
/// either, which Linux alone is without, nor `xvfb-run` to stand in for one.
fn notes_with_no_gpu() -> Option<Command> {
    let has_screen: bool = !cfg!(target_os = "linux") || ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|name| std::env::var_os(name).is_some());
    let mut command: Command = notes();
    if !has_screen {
        Command::new("xvfb-run").arg("--help").output().ok()?;
        let on_no_screen: Command = std::mem::replace(&mut command, Command::new("xvfb-run"));
        command.arg("-a").arg(on_no_screen.get_program());
        for (name, value) in on_no_screen.get_envs() {
            command.env(name, value.expect("set above"));
        }
    }
    // No PC has this one switched on.
    command.env("WGPU_BACKEND", "noop");
    Some(command)
}

/// With no graphics card on either side: the program inside draws on the CPU,
/// and its pictures come through memory. A note is written with the mouse and
/// the keys; each page looks as the CPU draws it in this process.
#[test]
fn a_program_inside_with_no_gpu_looks_as_the_cpu_draws_it() {
    let Some(command) = notes_with_no_gpu() else {
        println!("SKIPPED: no screen here, and no xvfb-run");
        return;
    };
    let is_on_xvfb: bool = command.get_program() == "xvfb-run";
    let gpu: Gpu = no_gpu();
    let mut inside: Inside = Inside::start_command(command, Way::Memory);
    let px_per_epx: PxPerEpx = PxPerEpx(1.25);
    let mut here: Here = Here::new(SIZE, px_per_epx);
    inside.guest.resize(SIZE, px_per_epx);
    inside.wait_until(&gpu, "the first picture", |guest| guest.picture().is_some() || !guest.is_running());
    if is_on_xvfb && inside.guest.process_id().is_none() {
        println!("SKIPPED: the notes program does not start on xvfb-run's screen");
        return;
    }

    let check = |inside: &mut Inside, here: &mut Here, what: &str| {
        inside.wait_until(&gpu, what, |guest| guest.is_at_rest());
        let shown: Picture = inside.guest.debug_read_from_memory().expect("a picture in memory");
        here.let_rest();
        assert_same(&shown, &turbodot::debug_cpu_picture(&mut here.program).expect("a picture"), what);
    };
    check(&mut inside, &mut here, "no GPU: the first page");
    for name in ["addNote", "noteText"] {
        let at: PointEpx = here.middle_of(name);
        here.click(at);
        inside.click(here.to_px(at));
        check(&mut inside, &mut here, &format!("no GPU: after a click on {name}"));
    }
    for letter in "Milk".chars() {
        here.program.key(Key::Char(letter), Mods::NONE);
        inside.guest.key(Key::Char(letter), Mods::NONE);
    }
    check(&mut inside, &mut here, "no GPU: typed");
    // An accent waits for its letter.
    inside.guest.compose("´");
    here.program.compose("´");
    check(&mut inside, &mut here, "no GPU: a letter being composed");
    let caret: RectPx = inside.guest.caret().expect("where the OS shows its choices");
    let expected: RectEpx = here.program.caret_box().expect("a caret");
    assert!((caret.x / px_per_epx - expected.x).0.abs() < 0.01 && (caret.y / px_per_epx - expected.y).0.abs() < 0.01, "{caret:?}, here {expected:?}");
    inside.guest.text("é");
    here.program.end_compose("é");
    check(&mut inside, &mut here, "no GPU: the letter");
    inside.guest.resize(WholeSizePx::new(1000, 700), px_per_epx);
    here.size = WholeSizePx::new(1000, 700).to_size_px() / px_per_epx;
    check(&mut inside, &mut here, "no GPU: larger");
    inside.guest.close();
    inside.wait_until(&gpu, "the close", |guest| !guest.is_running());
    assert_eq!(inside.guest.place(), GuestPlace::Ended { exit_code: Some(0) });
}

/// This test program, started once more to run `part` alone, with the variable
/// `PART` set.
fn this_test_program(part: &str) -> Command {
    let mut command: Command = Command::new(std::env::current_exe().expect("this test program"));
    command.args(["--ignored", "--exact", "--nocapture", part]).env(PART, part).stdout(Stdio::piped());
    command
}

/// Reads what such a program says until the number after `word`.
fn read_number(said: &mut BufReader<ChildStdout>, word: &str) -> u32 {
    loop {
        let mut line: String = String::new();
        assert!(said.read_line(&mut line).expect("it speaks") > 0, "it ended and said no {word:?}");
        if let Some((_, number)) = line.trim().split_once(word) {
            return number.trim().parse().expect("a number");
        }
    }
}

/// The variable that tells `the_launcher` and `the_outer_program` that they were
/// started for their part, and not as tests.
const PART: &str = "NOTES_TEST_PART";

/// This test program as a tool that builds and runs the notes program: a line
/// on its standard input has it end the program and start it again; the end of
/// its input ends both.
fn launcher() -> Command {
    let mut command: Command = this_test_program("the_launcher");
    command.stdin(Stdio::piped());
    command
}

#[test]
#[ignore = "no test: what `launcher` starts"]
fn the_launcher() {
    if std::env::var_os(PART).is_none() {
        return;
    }
    let mut program: Child = notes().spawn().expect("the notes program starts");
    println!("launcher {}", std::process::id());
    for line in std::io::stdin().lines() {
        program.kill().expect("it runs");
        program.wait().expect("it has ended");
        if line.is_ok_and(|line| line == "wait") {
            std::thread::sleep(Duration::from_millis(500));
        }
        program = notes().spawn().expect("the notes program starts again");
    }
    program.kill().expect("it runs");
    std::process::exit(7);
}

/// The command is another program, which ends the notes program and starts it
/// again: the last picture stays meanwhile, and the new program has the size
/// and the mouse of the one before. The end is that of the command.
#[test]
#[ignore = "needs a GPU adapter: run with --ignored on a machine that has one"]
fn a_command_that_starts_its_program_again() {
    let gpu: Gpu = gpu();
    for way in WAYS {
        let mut inside: Inside = Inside::start_command(launcher(), way);
        let mut to_launcher: ChildStdin = inside.guest.take_stdin().expect("it was asked for");
        let mut here: Here = Here::new(SIZE, PxPerEpx::ONE);
        inside.guest.resize(SIZE, PxPerEpx::ONE);
        inside.picture_at_rest(&gpu);
        let first: Option<u32> = inside.guest.process_id();
        here.picture_at_rest(&gpu);
        let button: PointEpx = here.middle_of("addNote");
        inside.click(here.to_px(button));
        inside.picture_at_rest(&gpu);

        to_launcher.write_all(b"wait\n").expect("it reads");
        inside.wait_until(&gpu, "the end of the first program", |guest| guest.place() == GuestPlace::Waiting);
        let kept: Picture = inside.guest.read_picture(&gpu.device, &gpu.queue).expect("the last picture");
        // A press on nobody.
        inside.click(PointPx::new(1.0, 1.0));
        inside.move_mouse(here.to_px(button));
        inside.wait_until(&gpu, "the second program", |guest| {
            assert!(guest.picture().is_some() && guest.is_running());
            guest.place() == GuestPlace::Inside
        });
        assert_same(&inside.guest.read_picture(&gpu.device, &gpu.queue).expect("the last picture"), &kept, &format!("{way:?}: before the second program has drawn"));
        here.program.hover(button);
        assert_same(&inside.picture_at_rest(&gpu), &here.picture_at_rest(&gpu), &format!("{way:?}: the second program, with the mouse over its button"));
        assert_ne!(inside.guest.process_id(), first);

        // At once, and with a button held down.
        let sample: PointerSample = PointerSample { finger: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::PRIMARY, ..PointerSample::at(PointEpx::ZERO) };
        inside.guest.pointer(Phase::Down, &sample, here.to_px(button));
        let second: Option<u32> = inside.guest.process_id();
        to_launcher.write_all(b"again\n").expect("it reads");
        inside.wait_until(&gpu, "the third program", |guest| guest.place() == GuestPlace::Inside && guest.process_id() != second);
        inside.guest.pointer(Phase::Move, &sample, here.to_px(button));
        assert_same(&inside.picture_at_rest(&gpu), &here.picture_at_rest(&gpu), &format!("{way:?}: the third program hears of no press"));
        inside.guest.pointer(Phase::Up, &PointerSample { buttons: Buttons::NONE, ..sample }, here.to_px(button));
        assert_same(&inside.picture_at_rest(&gpu), &here.picture_at_rest(&gpu), &format!("{way:?}: nor of its end"));

        drop(to_launcher);
        inside.wait_until(&gpu, "the end of the command", |guest| !guest.is_running());
        assert_eq!(inside.guest.place(), GuestPlace::Ended { exit_code: Some(7) });
    }
}

/// A command that goes on without its program is ended with `Guest`, once the
/// program has said goodbye.
#[test]
#[ignore = "needs a GPU adapter: run with --ignored on a machine that has one"]
fn a_command_that_goes_on_ends_with_its_handle() {
    let gpu: Gpu = gpu();
    let mut inside: Inside = Inside::start_command(launcher(), Way::Textures);
    // Held open, so that nothing but its end tells it.
    let _to_launcher: ChildStdin = inside.guest.take_stdin().expect("it was asked for");
    let mut said: BufReader<ChildStdout> = BufReader::new(inside.guest.take_stdout().expect("it was asked for"));
    let launcher_id: u32 = read_number(&mut said, "launcher");
    inside.wait_until(&gpu, "the start", |guest| guest.place() == GuestPlace::Inside);
    let program_id: u32 = inside.guest.process_id().expect("it said its process id");
    assert_ne!(program_id, launcher_id);
    drop(inside);
    wait_until_ended(program_id);
    wait_until_ended(launcher_id);
}

/// A program that was moved into a window of its own is in one again after its
/// command started it again.
#[test]
#[ignore = "needs a GPU adapter, and opens a window for a moment"]
fn a_program_in_its_own_window_comes_back_in_one() {
    let gpu: Gpu = gpu();
    let mut inside: Inside = Inside::start_command(launcher(), Way::Textures);
    let mut to_launcher: ChildStdin = inside.guest.take_stdin().expect("it was asked for");
    inside.guest.resize(SIZE, PxPerEpx::ONE);
    inside.picture_at_rest(&gpu);
    inside.guest.detach();
    inside.wait_until(&gpu, "the window", |guest| guest.place() == GuestPlace::InOwnWindow);
    let first: Option<u32> = inside.guest.process_id();
    to_launcher.write_all(b"again\n").expect("it reads");
    inside.wait_until(&gpu, "the second window", |guest| guest.place() == GuestPlace::InOwnWindow && guest.process_id() != first);
    inside.guest.attach();
    inside.wait_until(&gpu, "the way back", |guest| guest.place() == GuestPlace::Inside);
    inside.picture_at_rest(&gpu);
}

#[test]
#[ignore = "no test: what `a_program_inside_ends_when_its_outer_program_crashes` starts"]
fn the_outer_program() {
    if std::env::var_os(PART).is_none() {
        return;
    }
    let guest: Guest = Guest::start(notes(), Waker::for_test(|| {})).expect("the notes program starts");
    let start: Instant = Instant::now();
    while guest.place() != GuestPlace::Inside {
        assert!(start.elapsed() < LIMIT);
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("guest {}", guest.process_id().expect("it said its process id"));
    std::process::abort();
}

/// The outer program has no time to tell its guest: the connection does.
#[test]
#[ignore = "needs a GPU adapter: run with --ignored on a machine that has one"]
fn a_program_inside_ends_when_its_outer_program_crashes() {
    let mut outer: Child = this_test_program("the_outer_program").stderr(Stdio::null()).spawn().expect("this test program");
    let guest_id: u32 = read_number(&mut BufReader::new(outer.stdout.take().expect("piped")), "guest");
    assert!(!outer.wait().expect("it ends").success());
    wait_until_ended(guest_id);
}

/// Prints how long a move of the mouse takes to the new picture; and, for a
/// 60 Hz outer program whose mouse moves right before a frame and halfway
/// between two, how long the frame is held up and how many moves its picture is
/// behind. Run it in a release build:
///
///     cargo test --release -p turbodot-example-notes --test inside -- --ignored --nocapture how_long
#[test]
#[ignore = "measures: run it by its name in a release build"]
fn how_long_a_program_inside_takes() {
    let gpu: Gpu = gpu();
    for (width, height) in [(1280, 800), (2560, 1440)] {
        for way in WAYS {
            println!("{width} x {height}, {way:?}");
            let start: Instant = Instant::now();
            let mut inside: Inside = Inside::start(way);
            inside.guest.resize(WholeSizePx::new(width, height), PxPerEpx::ONE);
            inside.wait_until(&gpu, "the first picture", |guest| guest.picture().is_some());
            println!("  its first picture after its start: {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
            inside.wait_until(&gpu, "the GPU's picture", |guest| guest.is_at_rest());
            println!("  its GPU's first: {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);

            // Over the buttons at the bottom, so that each move changes what is
            // lit.
            let place = |turn: u32| PointPx::new(40.0 + (turn * 90 % 400) as f32, height as f32 - 80.0);
            let mut moves: Vec<f64> = Vec::new();
            for turn in 0..300 {
                let sent: Instant = Instant::now();
                inside.move_mouse(place(turn));
                inside.wait_until(&gpu, "the answer", |guest| guest.messages_not_shown() == 0);
                moves.push(sent.elapsed().as_secs_f64() * 1000.0);
            }
            println!("  a move to its picture: {} ms", spread(moves));

            for before_frame in [Duration::ZERO, Duration::from_millis(8)] {
                let (mut held_up, mut behind): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
                for frame in 0..120 {
                    // As a screen paces them: a frame that is late has none
                    // right after it.
                    std::thread::sleep(Duration::from_micros(16_667) - before_frame);
                    inside.move_mouse(place(frame));
                    std::thread::sleep(before_frame);
                    let update: Instant = Instant::now();
                    inside.guest.update(&gpu.device, &gpu.queue);
                    held_up.push(update.elapsed().as_secs_f64() * 1000.0);
                    behind.push(inside.guest.messages_not_shown() as f64);
                }
                println!("  a move {} ms before a frame: the frame is held up {} ms, moves behind {}", before_frame.as_millis(), spread(held_up), spread(behind));
            }
        }
    }
}

/// The middle and the near worst of `values`.
fn spread(mut values: Vec<f64>) -> String {
    values.sort_by(f64::total_cmp);
    format!("{:.2} (95 %: {:.2})", values[values.len() / 2], values[values.len() * 95 / 100])
}

fn kill(process_id: u32) {
    let id: String = process_id.to_string();
    let (program, arguments): (&str, Vec<&str>) = if cfg!(windows) { ("taskkill", vec!["/F", "/PID", &id]) } else { ("kill", vec!["-9", &id]) };
    assert!(Command::new(program).args(arguments).output().expect("the OS ends a process").status.success());
}

fn wait_until_ended(process_id: u32) {
    let start: Instant = Instant::now();
    while is_running(process_id) {
        assert!(start.elapsed() < LIMIT, "it goes on without its outer program");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn is_running(process_id: u32) -> bool {
    let id: String = process_id.to_string();
    if cfg!(windows) {
        let list = Command::new("tasklist").args(["/NH", "/FI", &format!("PID eq {id}")]).output().expect("the OS lists its processes");
        String::from_utf8_lossy(&list.stdout).contains(&id)
    } else {
        Command::new("kill").args(["-0", &id]).output().expect("the OS knows its processes").status.success()
    }
}
