//! The keeper with real programs (docs/todo-updates.md/UP6): a keeper runs on a
//! thread of the test, and two windows, one after the other, talk to it. The
//! second goes on with what the first started, as after a restart for an
//! update.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use storvald::claude_code::ProgramStart;
use storvald::keeper::KeptRun;
use storvald::keeper_link::{KeeperStart, KeptPrograms};
use storvald::programs::{Console, ConsoleSize, FromConsole, FromProgram, HearConsole, Programs};

/// A data folder of one test's own.
fn data_for(name: &str) -> PathBuf {
    let data: PathBuf = std::env::temp_dir().join(format!("storvald_keeper_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("a test folder can be made");
    data
}

/// Runs a keeper for the data folder `data` on a thread.
fn run_keeper(data: &Path) {
    let data: PathBuf = data.to_path_buf();
    std::thread::spawn(move || storvald::keeper::run(&data).expect("the keeper runs"));
}

/// A data folder of one test's own, with a keeper for it that listens.
fn keeper_for(name: &str) -> PathBuf {
    let data: PathBuf = data_for(name);
    run_keeper(&data);
    wait("the keeper says where it listens", || data.join(storvald::keeper::FILE_NAME).is_file());
    data
}

/// A window's programs.
fn window(data: &Path) -> Arc<dyn Programs> {
    Arc::new(KeptPrograms::new(data, KeeperStart::None))
}

fn start(program: &str, args: &[&str]) -> ProgramStart {
    ProgramStart { program: program.into(), args: args.iter().map(|arg| arg.to_string()).collect(), folder: std::env::temp_dir(), left_out: Vec::new() }
}

#[track_caller]
fn wait(what: &str, is_it: impl Fn() -> bool) {
    let began: Instant = Instant::now();
    while !is_it() {
        assert!(began.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What a console wrote, kept for the test to read.
fn written_into(written: &Arc<Mutex<Vec<u8>>>) -> HearConsole {
    let written: Arc<Mutex<Vec<u8>>> = written.clone();
    Box::new(move |said: FromConsole| {
        if let FromConsole::Wrote(bytes) = said {
            written.lock().unwrap().extend(bytes);
        }
    })
}

fn text(written: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8_lossy(&written.lock().unwrap()).into_owned()
}

/// A window whose keeper still starts goes on meanwhile: what it says of its
/// chats waits for no keeper. The keeper is found once it listens.
///
/// Red when a first chat holds the window until its keeper runs.
#[test]
fn a_window_goes_on_while_its_keeper_starts() {
    let data: PathBuf = data_for("slow");
    let programs: Arc<dyn Programs> = window(&data);
    let of_thread: Arc<dyn Programs> = programs.clone();
    let start = std::thread::spawn(move || of_thread.get_ready());
    // The thread waits for the keeper by then.
    std::thread::sleep(Duration::from_millis(100));
    let asked: Instant = Instant::now();
    programs.keep_note("chat:1", json!({ "is_working": true }));
    programs.turn_over("chat:1");
    assert!(asked.elapsed() < Duration::from_secs(2) && !start.is_finished(), "{:?}", asked.elapsed());
    run_keeper(&data);
    assert_eq!(start.join().expect("it ends"), Ok(()));
    programs.leave(true);
}

/// A terminal's program goes on while its window is gone, and the next window
/// sees what it wrote before and since.
///
/// Red when a restart ends the program, or the next window starts on an empty
/// screen.
#[test]
fn a_terminals_program_goes_on_in_the_next_window() {
    let data: PathBuf = keeper_for("console");
    let first: Arc<dyn Programs> = window(&data);
    let program: ProgramStart = if cfg!(windows) { start("cmd", &["/C", "echo before & ping -n 3 127.0.0.1 >nul & echo after"]) } else { start("sh", &["-c", "echo before; sleep 2; echo after"]) };
    let written: Arc<Mutex<Vec<u8>>> = Arc::default();
    let console: Box<dyn Console> = first.start_on_console("terminal:1", &program, ConsoleSize { columns: 80, lines: 24 }, written_into(&written)).expect("it starts in the keeper");
    // Windows' console asks where the cursor is, and shows nothing before a
    // terminal answers: a window's terminal does.
    if cfg!(windows) {
        wait("Windows' console asks where the cursor is", || text(&written).contains("\x1b[6n"));
        console.write(b"\x1b[1;1R".to_vec());
    }
    wait("it writes", || text(&written).contains("before"));
    first.leave(false);
    // As at the end of the window: its consoles are let go of.
    drop(console);

    let second: Arc<dyn Programs> = window(&data);
    assert_eq!(second.kept(), [KeptRun { key: "terminal:1".to_string(), has_console: true, has_ended: false }]);
    let again: Arc<Mutex<Vec<u8>>> = Arc::default();
    let (_console, size): (Box<dyn Console>, ConsoleSize) = second.attach_console("terminal:1", written_into(&again)).expect("the next window hears it again");
    assert_eq!(size, ConsoleSize { columns: 80, lines: 24 });
    wait("what it wrote before comes first, then what it writes since", || {
        let text: String = text(&again);
        text.rfind("before").zip(text.rfind("after")).is_some_and(|(before, after)| before < after)
    });
    assert!(second.attach_console("terminal:2", written_into(&again)).is_none(), "no such program");
    second.leave(true);
}

/// A chat's program goes on while its window is gone. The next window hears
/// again the lines of the turn the first one took in, then what came since,
/// once each; and gets what the first one noted.
///
/// Red when a line is heard twice as new, one is lost, or the note is.
#[test]
fn a_chats_lines_are_heard_once_after_a_restart() {
    let data: PathBuf = keeper_for("piped");
    let first: Arc<dyn Programs> = window(&data);
    // Each line back at once: `findstr` holds what it writes until its input
    // ends.
    let echo: ProgramStart = if cfg!(windows) { start("powershell", &["-NoProfile", "-Command", "while ($null -ne ($line = [Console]::In.ReadLine())) { [Console]::Out.WriteLine($line); [Console]::Out.Flush() }"]) } else { start("cat", &[]) };
    let (heard, hears): (Sender<FromProgram>, Receiver<FromProgram>) = mpsc::channel();
    let to_program: Sender<String> = first.start_piped("chat:1", echo, Box::new(move |said| drop(heard.send(said))));
    let next = |hears: &Receiver<FromProgram>| hears.recv_timeout(Duration::from_secs(20)).expect("it answers");
    to_program.send("one".to_string()).expect("it takes lines");
    assert_eq!(next(&hears), FromProgram::Line("one".to_string()));
    // The turn is over: "one" is not needed again.
    first.turn_over("chat:1");
    to_program.send("two".to_string()).expect("it takes lines");
    assert_eq!(next(&hears), FromProgram::Line("two".to_string()));
    first.keep_note("chat:1", json!({ "is_working": true }));
    first.leave(false);
    // Said as the window ends: nobody hears it any more.
    drop(to_program);
    std::thread::sleep(Duration::from_millis(300));

    let second: Arc<dyn Programs> = window(&data);
    let (heard, hears): (Sender<FromProgram>, Receiver<FromProgram>) = mpsc::channel();
    let (to_program, note) = second.attach_piped("chat:1", Box::new(move |said| drop(heard.send(said)))).expect("the next window hears it again");
    assert_eq!(note, json!({ "is_working": true }));
    assert_eq!(next(&hears), FromProgram::Again("two".to_string()));
    assert_eq!(next(&hears), FromProgram::CaughtUp);
    to_program.send("three".to_string()).expect("it takes lines");
    assert_eq!(next(&hears), FromProgram::Line("three".to_string()));
    // Let go of by its chat, it ends, and the keeper forgets it.
    drop(to_program);
    wait("the keeper forgets it", || second.kept().is_empty());
    second.leave(true);
}
