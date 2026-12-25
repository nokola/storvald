use std::io::Read;
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;

use super::*;
use crate::loader::tests::{ONE_AT_A_TIME, call_at};
use crate::message::{Asked, DataKind, Function, TestRun};
use crate::test_code::*;

/// The other end: what Rinko would say and hear.
struct Rinko {
    stream: TcpStream,
    /// One test at a time: a program has one byte that stops, and one hook.
    _alone: MutexGuard<'static, ()>,
}

impl Rinko {
    fn start() -> (Rinko, Player) {
        let alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        // A test before can end with its last run asked to stop and never begun.
        stop::clear();
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let player: Player = Player::connect_to(&format!("{}:a word", listener.local_addr().unwrap().port())).unwrap();
        let mut rinko: Rinko = Rinko { stream: listener.accept().unwrap().0, _alone: alone };
        rinko.stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut said: Vec<u8> = vec![0; greeting("a word").len()];
        rinko.stream.read_exact(&mut said).unwrap();
        assert_eq!(String::from_utf8(said).unwrap(), greeting("a word"));
        (rinko, player)
    }

    fn says(&mut self, message: ToPlayer) {
        write_frame(&mut self.stream, &message).unwrap();
    }

    fn sends(&mut self, number: u64, functions: Vec<Function>) {
        self.says(ToPlayer::Change(Change { number, functions, ..Change::default() }));
    }

    fn hears(&mut self) -> FromPlayer {
        read_frame(&mut self.stream).unwrap().expect("the player speaks")
    }
}

fn run(name: &str) -> ToPlayer {
    ToPlayer::Run { name: name.into() }
}

fn applied(change: u64) -> FromPlayer {
    FromPlayer::Applied { change, why_not: None }
}

#[test]
fn a_program_without_frames_runs_what_it_is_asked_to() {
    let (mut rinko, player) = Rinko::start();
    let main: JoinHandle<i32> = thread::spawn(move || player.serve());

    rinko.sends(1, vec![Asm::new().call(function("seven")).end("main"), Asm::new().number(7).end("seven")]);
    rinko.says(run("main"));
    assert_eq!(rinko.hears(), applied(1));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "main".into(), code: 7, panicked: false });

    rinko.sends(2, vec![Asm::new().call(function("not_sent")).end("seven")]);
    assert_eq!(rinko.hears(), FromPlayer::Applied { change: 2, why_not: Some("there is no live function `not_sent`".into()) });
    rinko.says(run("nowhere"));
    assert_eq!(rinko.hears(), FromPlayer::Panicked(Panic { message: "there is no live function `nowhere`".into(), ..Panic::default() }));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "nowhere".into(), code: 101, panicked: true });

    rinko.says(run("main"));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "main".into(), code: 7, panicked: false });
    rinko.says(ToPlayer::Quit);
    assert_eq!(main.join().unwrap(), 7);
}

/// A change goes in while `main` runs: it calls `step` until that returns
/// something else than 0.
#[test]
fn a_change_goes_in_while_the_program_runs() {
    let (mut rinko, player) = Rinko::start();
    let main: JoinHandle<i32> = thread::spawn(move || player.serve());
    // `test eax, eax; je` back to the call
    let steps: Function = Asm::new().call(function("step")).bytes(&[0x85, 0xc0, 0x74, 0xf7]).end("main");
    rinko.sends(1, vec![steps, Asm::new().number(0).end("step")]);
    rinko.says(run("main"));
    assert_eq!(rinko.hears(), applied(1));
    thread::sleep(Duration::from_millis(50));
    rinko.sends(2, vec![Asm::new().number(5).end("step")]);
    // Two threads say them: the one that took the change in, and `main`'s.
    let heard: [FromPlayer; 2] = [rinko.hears(), rinko.hears()];
    for message in [applied(2), FromPlayer::Finished { name: "main".into(), code: 5, panicked: false }] {
        assert!(heard.contains(&message), "{heard:?}");
    }
    drop(rinko);
    assert_eq!(main.join().unwrap(), 5);
}

#[test]
fn a_loop_ends_when_it_is_asked_to_stop() {
    let (mut rinko, player) = Rinko::start();
    let main: JoinHandle<i32> = thread::spawn(move || player.serve());
    // Nothing runs: this stops nothing, now or later.
    rinko.says(ToPlayer::Stop);
    rinko.sends(1, vec![Asm::new().loop_until_stopped().end("main"), Asm::new().number(3).end("three")]);
    rinko.says(run("three"));
    assert_eq!(rinko.hears(), applied(1));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "three".into(), code: 3, panicked: false });

    rinko.says(run("main"));
    thread::sleep(Duration::from_millis(50));
    rinko.says(ToPlayer::Stop);
    let calls = vec![("main".to_owned(), "main.rs".to_owned(), 11)];
    assert_eq!(rinko.hears(), FromPlayer::Panicked(Panic { message: "stopped".into(), file: "main.rs".into(), line: 11, calls }));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "main".into(), code: 101, panicked: true });

    // To quit it, too, the loop has to end.
    rinko.says(run("main"));
    thread::sleep(Duration::from_millis(50));
    rinko.says(ToPlayer::Quit);
    assert_eq!(main.join().unwrap(), 101);
}

/// What a program with a window does: `frame` runs live code and catches what
/// it panics with, then lets changes in.
struct Window {
    player: Player,
    woken: Receiver<()>,
}

impl Window {
    fn open(player: Player) -> Window {
        let (wake, woken) = channel();
        player.on_waiting(move || _ = wake.send(()));
        Window { player, woken }
    }

    fn frame(&self) -> (Option<i32>, Applied) {
        let frame: Option<usize> = self.player.program().function("frame");
        let shown: Option<i32> = frame.and_then(|frame| panic::catch_unwind(|| call_at(frame)).ok());
        (shown, self.player.apply_waiting())
    }
}

#[test]
fn a_change_waits_for_the_place_between_two_frames() {
    let (mut rinko, player) = Rinko::start();
    let window: Window = Window::open(player);
    rinko.sends(1, vec![Asm::new().number(1).end("frame")]);
    window.woken.recv().unwrap();
    assert_eq!(window.player.program().function("frame"), None);
    assert_eq!(window.frame(), (None, Applied { has_new_code: true, shall_quit: false }));
    assert_eq!(rinko.hears(), applied(1));
    assert_eq!(window.frame(), (Some(1), Applied::default()));

    // A test runs between two frames.
    rinko.says(run("frame"));
    window.woken.recv().unwrap();
    assert_eq!(window.frame(), (Some(1), Applied::default()));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "frame".into(), code: 1, panicked: false });

    rinko.says(ToPlayer::Quit);
    window.woken.recv().unwrap();
    assert_eq!(window.frame(), (Some(1), Applied { has_new_code: false, shall_quit: true }));
}

/// A change of a type: `convert` runs once, after the new code is in place and
/// before the next frame.
#[test]
fn values_are_converted_between_two_frames() {
    let (mut rinko, player) = Rinko::start();
    let converted = |number: u64, functions: Vec<Function>, convert: &[&str]| ToPlayer::Change(Change { number, functions, data: vec![crate::message::Data { init: None, ..made_by("COUNT", DataKind::Static, "") }], convert: convert.iter().map(|name| name.to_string()).collect(), ..Change::default() });
    let window: Window = Window::open(player);
    let count = || Asm::new().load(data("COUNT")).end("frame");
    rinko.says(converted(1, vec![count()], &[]));
    window.woken.recv().unwrap();
    assert!(window.frame().1.has_new_code);
    assert_eq!(rinko.hears(), applied(1));

    rinko.says(converted(2, vec![Asm::new().add_to(data("COUNT"), 3).end("convert")], &["convert", "convert"]));
    window.woken.recv().unwrap();
    assert_eq!(window.frame(), (Some(0), Applied { has_new_code: true, shall_quit: false }));
    assert_eq!(rinko.hears(), applied(2));
    assert_eq!(window.frame().0, Some(6));

    rinko.says(converted(3, vec![], &["nowhere", "convert"]));
    window.woken.recv().unwrap();
    window.frame();
    assert_eq!(rinko.hears(), FromPlayer::ValuesLost { change: 3, why: "there is no live function `nowhere`".into() });
    assert_eq!(window.frame().0, Some(6));
}

/// A thread is in `main`, which has a value of a type that changed.
#[test]
fn a_change_does_not_go_in_while_a_thread_has_an_old_value() {
    let (mut rinko, player) = Rinko::start();
    let main: JoinHandle<i32> = thread::spawn(move || player.serve());
    rinko.sends(1, vec![Asm::new().loop_until_stopped().end("main"), Asm::new().number(1).end("frame")]);
    rinko.says(run("main"));
    assert_eq!(rinko.hears(), applied(1));
    let with_held = |number: u64, function: &str| ToPlayer::Change(Change { number, functions: vec![Asm::new().number(2).end("frame")], held: vec![crate::message::HeldValue { function: function.into(), why: "`main` runs".into() }], ..Change::default() });
    // It can take a moment until `main` runs, so asked for until it does.
    let mut number: u64 = 2;
    let last: FromPlayer = loop {
        rinko.says(with_held(number, "main"));
        match rinko.hears() {
            heard if heard == applied(number) && number < 1000 => number += 1,
            heard => break heard,
        }
    };
    assert_eq!(last, FromPlayer::ValuesLost { change: number, why: "`main` runs".into() });
    rinko.says(with_held(1001, "frame"));
    // Linux doesn't say where a thread is that runs without a break: it can be in
    // any function.
    let of_other: FromPlayer = if cfg!(target_os = "linux") { FromPlayer::ValuesLost { change: 1001, why: "`main` runs".into() } } else { applied(1001) };
    assert_eq!(rinko.hears(), of_other);

    rinko.says(ToPlayer::Stop);
    assert!(matches!(rinko.hears(), FromPlayer::Panicked(_)));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "main".into(), code: 101, panicked: true });
    rinko.says(ToPlayer::Quit);
    assert_eq!(main.join().unwrap(), 101);
}

/// A thread is in `main`, which is another one now. Then it leaves.
///
/// Linux doesn't say where a thread is that runs without a break, as this one does.
#[cfg(not(target_os = "linux"))]
#[test]
fn a_thread_that_stays_in_old_code_is_told_until_it_leaves() {
    let (mut rinko, player) = Rinko::start();
    let served: Player = player.clone();
    let main: JoinHandle<i32> = thread::spawn(move || served.serve());
    rinko.sends(1, vec![Asm::new().loop_until_stopped().end("main"), Asm::new().number(1).end("frame")]);
    assert_eq!(rinko.hears(), applied(1));
    rinko.says(run("main"));
    // A moment after it is said to run, it does.
    while !player.state().is_running {
        thread::yield_now();
    }
    thread::sleep(Duration::from_millis(100));
    // A thread that knows where `frame` is does not run it.
    let of_frame: Vec<calls::Placed> = calls::placed_as(|name| name == crate::name::Name::of("frame"));
    let (is_over, over) = channel::<()>();
    let (knows, known) = channel();
    let knowing: JoinHandle<()> = thread::spawn(move || {
        let starts: [usize; 8] = std::hint::black_box(std::array::from_fn(|at| of_frame[at % of_frame.len()].start));
        knows.send(()).unwrap();
        _ = over.recv();
        std::hint::black_box(&starts);
    });
    known.recv().unwrap();
    let once: Vec<Target> = ["main", "frame"].map(function).to_vec();
    rinko.says(ToPlayer::Change(Change { number: 2, once, ..change(vec![Asm::new().number(7).end("main"), Asm::new().number(2).end("frame")], vec![]) }));
    assert_eq!(rinko.hears(), applied(2));
    assert_eq!(rinko.hears(), FromPlayer::TooLate(vec![function("main")]));

    rinko.says(ToPlayer::Stop);
    let mut heard: Vec<FromPlayer> = Vec::new();
    while !heard.iter().any(|one| matches!(one, FromPlayer::Finished { .. })) {
        heard.push(rinko.hears());
    }
    // The thread has to end: one that waits for the next run can still have an address
    // of `main` on its stack, where nothing has been written since.
    rinko.says(ToPlayer::Quit);
    assert_eq!(main.join().unwrap(), 101);
    while !heard.contains(&FromPlayer::TooLate(Vec::new())) {
        heard.push(rinko.hears());
    }
    drop(is_over);
    knowing.join().unwrap();
}

/// `main` works before it opens its window, and a change goes in at once
/// meanwhile: the first look between two frames says so. The change that was
/// there before `main` ran is no news.
#[test]
fn a_change_from_before_the_window_is_news_to_it() {
    let (mut rinko, player) = Rinko::start();
    let served: Player = player.clone();
    let main: JoinHandle<i32> = thread::spawn(move || served.serve());
    rinko.sends(1, vec![Asm::new().loop_until_stopped().end("main"), Asm::new().number(1).end("frame")]);
    rinko.says(run("main"));
    assert_eq!(rinko.hears(), applied(1));
    let started: Instant = Instant::now();
    while !player.state().is_running {
        assert!(started.elapsed() < Duration::from_secs(20), "`main` does not run");
        thread::yield_now();
    }
    assert_eq!(player.apply_waiting(), Applied::default());

    rinko.sends(2, vec![Asm::new().number(2).end("frame")]);
    assert_eq!(rinko.hears(), applied(2));
    let window: Window = Window::open(player);
    let (_, mut first): (Option<i32>, Applied) = window.frame();
    if !first.has_new_code {
        window.woken.recv().unwrap();
        first = window.frame().1;
    }
    assert!(first.has_new_code);
    assert_eq!(window.frame(), (Some(2), Applied::default()));

    rinko.says(ToPlayer::Stop);
    assert!(matches!(rinko.hears(), FromPlayer::Panicked(_)));
    assert_eq!(rinko.hears(), FromPlayer::Finished { name: "main".into(), code: 101, panicked: true });
    rinko.says(ToPlayer::Quit);
    assert_eq!(main.join().unwrap(), 101);
}

/// `frame` never ends. The change that fixes it waits for it, so it is
/// stopped. A loop on another thread runs on.
#[test]
fn a_frame_that_never_ends_is_stopped_for_the_change_that_waits() {
    let (mut rinko, player) = Rinko::start();
    let window: Window = Window::open(player);
    // The other thread's: counts in `TURNS`, and ends when `IS_OVER` is 1.
    let other: Function = Asm::new().loop_until_over().end("other");
    let numbers = ["TURNS", "IS_OVER"].map(|name| crate::message::Data { init: None, ..made_by(name, DataKind::Static, "") });
    let functions: Vec<Function> = vec![Asm::new().loop_until_stopped().end("frame"), other, Asm::new().load(data("TURNS")).end("turns"), Asm::new().add_to(data("IS_OVER"), 1).end("end other")];
    rinko.says(ToPlayer::Change(Change { number: 1, functions, data: numbers.into(), ..Change::default() }));
    window.woken.recv().unwrap();
    assert!(window.player.apply_waiting().has_new_code);
    assert_eq!(rinko.hears(), applied(1));
    let address_of = |name: &str| window.player.program().function(name).unwrap();
    let (other, turns, end_other) = (address_of("other"), address_of("turns"), address_of("end other"));
    let other: JoinHandle<i32> = thread::spawn(move || call_at(other));

    rinko.sends(2, vec![Asm::new().number(2).end("frame")]);
    let started: Instant = Instant::now();
    assert_eq!(window.frame(), (None, Applied { has_new_code: true, shall_quit: false }));
    // A busy computer takes its time.
    assert!((2.0..15.0).contains(&started.elapsed().as_secs_f32()), "{:?}", started.elapsed());
    let FromPlayer::Panicked(panic) = rinko.hears() else { panic!("the player tells what it stopped") };
    assert_eq!((crate::last_panic(), crate::last_panic()), (Some(panic.clone()), None), "the program can say it too");
    let Panic { message, file, line, .. } = panic;
    assert_eq!((message.as_str(), file.as_str(), line), ("stopped: this ran for more than 2 seconds and a change was waiting", "frame.rs", 11));
    assert_eq!(rinko.hears(), applied(2));
    assert_eq!(window.frame(), (Some(2), Applied::default()));

    let (turns_before, started): (i32, Instant) = (call_at(turns), Instant::now());
    while call_at(turns) == turns_before {
        assert!(started.elapsed() < Duration::from_secs(20), "the other thread was stopped too");
        thread::yield_now();
    }
    call_at(end_other);
    other.join().unwrap();
}

#[test]
fn a_test_says_how_it_ended() {
    let (mut rinko, player) = Rinko::start();
    let main: JoinHandle<i32> = thread::spawn(move || player.serve());
    let test = |number: u32, name: &str| ToPlayer::Test(TestRun { number, name: name.into(), thread: format!("tests::{name}"), keeps_prints: None });
    rinko.sends(1, vec![Asm::new().number(0).end("passes"), Asm::new().loop_until_stopped().end("panics"), Asm::new().number(1).end("fails")]);
    assert_eq!(rinko.hears(), applied(1));

    // One after the other. The next one begins while the player tells of the
    // last.
    for (number, name) in [(1, "passes"), (2, "fails"), (3, "nowhere")] {
        rinko.says(test(number, name));
    }
    rinko.says(ToPlayer::TestsAtOnce { count: 1 });
    let end_of = |one: FromPlayer| match one {
        FromPlayer::Tested { number, code, panic, .. } => Some((number, code, panic.map(|panic| panic.message))),
        _ => None,
    };
    // Each says that it begins, too.
    let ends: Vec<(u32, i32, Option<String>)> = (0..6).map(|_| rinko.hears()).filter_map(end_of).collect();
    assert_eq!(ends, [(1, 0, None), (2, 1, None), (3, 101, Some("there is no live function `nowhere`".to_string()))]);

    // Another one passes while the first one runs.
    rinko.says(test(4, "panics"));
    rinko.says(test(5, "passes"));
    assert_eq!(rinko.hears(), FromPlayer::TestStarted { number: 4 });
    rinko.says(ToPlayer::TestsAtOnce { count: 2 });
    assert_eq!(rinko.hears(), FromPlayer::TestStarted { number: 5 });
    assert!(matches!(rinko.hears(), FromPlayer::Tested { number: 5, code: 0, .. }));
    rinko.says(ToPlayer::TellPrinted { number: 4 });
    assert_eq!(rinko.hears(), FromPlayer::Printed { number: 4, printed: String::new() });
    stop::ask(Why::Asked);
    let FromPlayer::Panicked(told) = rinko.hears() else { panic!("the panic is news too") };
    let FromPlayer::Tested { number: 4, code: 101, panic, .. } = rinko.hears() else { panic!("it is over") };
    assert_eq!(panic, Some(told));
    rinko.says(ToPlayer::Quit);
    main.join().unwrap();
}

/// What somebody asks wakes a program with frames, also when it came before the
/// first one, and is answered whenever the program is ready to.
#[test]
fn an_ask_waits_for_the_window_and_for_its_answer() {
    let (mut rinko, player) = Rinko::start();
    let asked = |number: u32, word: &str| Asked { number, words: vec![word.into()], folder: "/games".into() };
    rinko.says(ToPlayer::Ask(asked(1, "page")));
    let started: Instant = Instant::now();
    while player.state().asks.is_empty() {
        assert!(started.elapsed() < Duration::from_secs(20), "the ask does not come");
        thread::yield_now();
    }
    let window: Window = Window::open(player);
    rinko.says(ToPlayer::Ask(asked(2, "dance")));
    window.woken.recv().unwrap();
    assert_eq!([window.player.take_asked(), window.player.take_asked(), window.player.take_asked()], [Some(asked(1, "page")), Some(asked(2, "dance")), None]);

    window.player.answer(2, Err("it can't".into()));
    window.player.answer(1, Ok("a page".into()));
    assert_eq!(rinko.hears(), FromPlayer::Answer { number: 2, text: "it can't".into(), is_done: false });
    assert_eq!(rinko.hears(), FromPlayer::Answer { number: 1, text: "a page".into(), is_done: true });
}

/// What is typed in a page's file waits for the program, whether it has frames
/// already or not, and is told once.
#[test]
fn texts_wait_until_they_are_taken() {
    let (mut rinko, player) = Rinko::start();
    let typed = |text: Option<&str>| FileText { path: "ui/a.gogo".into(), text: text.map(str::to_owned) };
    let (wake, wakes) = channel();
    rinko.says(ToPlayer::FileText(typed(Some("one"))));
    while player.state().texts.is_empty() {
        thread::sleep(Duration::from_millis(1));
    }
    player.on_waiting(move || _ = wake.send(()));
    rinko.says(ToPlayer::FileText(typed(None)));
    wakes.recv_timeout(Duration::from_secs(20)).expect("a text wakes the program");
    assert_eq!(player.take_texts(), [typed(Some("one")), typed(None)]);
    assert_eq!(player.take_texts(), []);
}

/// Red when Rinko waits for the end of another program that this one started,
/// and that knows nothing of Rinko: with a handle from `try_clone`, or without
/// `keep_own_pipes`.
#[test]
fn what_rinko_hears_ends_with_the_program() {
    if env::var_os(WHERE).is_some() {
        // The program, which is this test again.
        connect().expect("the test listens");
        let mut goes_on: Command = if cfg!(windows) { Command::new("ping") } else { Command::new("sleep") };
        goes_on.args(if cfg!(windows) { &["-n", "31", "127.0.0.1"][..] } else { &["30"] }).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[expect(clippy::zombie_processes, reason = "it outlives this one")]
        goes_on.spawn().unwrap();
        return;
    }
    let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut program: Command = Command::new(env::current_exe().unwrap());
    program.args(["--exact", "connection::tests::what_rinko_hears_ends_with_the_program"]).env(WHERE, format!("{}:a word", listener.local_addr().unwrap().port()));
    let program: Child = program.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (of_output, ended) = channel::<&str>();
    let of_connection = of_output.clone();
    thread::spawn(move || {
        program.wait_with_output().unwrap();
        of_output.send("its output")
    });
    thread::spawn(move || {
        _ = listener.accept().unwrap().0.read_to_end(&mut Vec::new());
        of_connection.send("its connection")
    });
    let mut both = [(); 2].map(|()| ended.recv_timeout(Duration::from_secs(15)).unwrap_or("nothing"));
    both.sort_unstable();
    assert_eq!(both, ["its connection", "its output"]);
}
