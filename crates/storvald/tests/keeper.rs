//! The keeper with real programs (docs/todo-updates.md/UP6): a keeper runs on a
//! thread of the test, and two windows, one after the other, talk to it. The
//! second goes on with what the first started, as after a restart for an
//! update.

use std::io::Write;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use storvald::claude_code::ProgramStart;
use storvald::keeper::{FILE_NAME, KeeperFile, KeptRun};
use storvald::keeper_link::{KeeperStart, KeptPrograms};
use storvald::programs::{Console, ConsoleSize, FromConsole, FromProgram, HearConsole, Programs};

use crate::place::own_folder::own_folder;

/// A data folder of one test's own.
fn data_for(name: &str) -> PathBuf {
    own_folder(&format!("keeper_{name}"))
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

/// A program that gives each line back at once, `mark` before it. Once its
/// input ends it waits a second, says "late", and ends.
///
/// Needed on Windows in place of `findstr`, which holds what it writes until its
/// input ends.
fn echo(mark: &str) -> ProgramStart {
    if cfg!(windows) {
        start("powershell", &["-NoProfile", "-Command", &format!("while ($null -ne ($line = [Console]::In.ReadLine())) {{ [Console]::Out.WriteLine('{mark}' + $line); [Console]::Out.Flush() }}; Start-Sleep 1; [Console]::Out.WriteLine('late')")])
    } else {
        start("sh", &["-c", &format!("while IFS= read -r line; do printf '%s\\n' \"{mark}$line\"; done; sleep 1; echo late")])
    }
}

/// Starts `program` as `chat:1`.
///
/// Returns what its lines go to it through, and what it says.
fn start_chat(window: &Arc<dyn Programs>, program: ProgramStart) -> (Sender<String>, Receiver<FromProgram>) {
    let (heard, hears): (Sender<FromProgram>, Receiver<FromProgram>) = mpsc::channel();
    (window.start_piped("chat:1", program, Box::new(move |said| drop(heard.send(said)))), hears)
}

#[track_caller]
fn next(hears: &Receiver<FromProgram>) -> FromProgram {
    hears.recv_timeout(Duration::from_secs(20)).expect("it answers")
}

/// A connection with a keeper that a test can break: a window for `data` talks
/// to the keeper through it.
struct Breakable {
    data: PathBuf,
    open: Arc<Mutex<Vec<TcpStream>>>,
}

impl Breakable {
    fn to(keeper: &Path, name: &str) -> Breakable {
        let data: PathBuf = data_for(name);
        let file: KeeperFile = serde_json::from_slice(&std::fs::read(keeper.join(FILE_NAME)).expect("the keeper listens")).expect("it says where");
        let listener: TcpListener = TcpListener::bind(("127.0.0.1", 0)).expect("a place to listen");
        let port: u16 = listener.local_addr().expect("it has one").port();
        std::fs::write(data.join(FILE_NAME), serde_json::to_vec(&KeeperFile { port, ..file.clone() }).expect("it is JSON")).expect("the file can be written");
        let open: Arc<Mutex<Vec<TcpStream>>> = Arc::default();
        let connected: Arc<Mutex<Vec<TcpStream>>> = open.clone();
        std::thread::spawn(move || {
            for window in listener.incoming().map_while(Result::ok) {
                let keeper: TcpStream = TcpStream::connect(("127.0.0.1", file.port)).expect("the keeper listens");
                for (from, to) in [(&window, &keeper), (&keeper, &window)] {
                    let (mut from, mut to): (TcpStream, TcpStream) = (from.try_clone().unwrap(), to.try_clone().unwrap());
                    std::thread::spawn(move || {
                        let _ = std::io::copy(&mut from, &mut to);
                        let _ = to.shutdown(Shutdown::Both);
                    });
                }
                connected.lock().unwrap().extend([window, keeper]);
            }
        });
        Breakable { data, open }
    }

    fn breaks(&self) {
        for stream in self.open.lock().unwrap().drain(..) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Has the window hear what no keeper says: it listens no more, and could
    /// still be heard.
    fn says_nonsense(&self) {
        let no_frame: [u8; 9] = [1, 0, 0, 0, b'?', 0, 0, 0, 0];
        self.open.lock().unwrap()[0].write_all(&no_frame).expect("the window listens");
    }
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
    let (to_program, hears): (Sender<String>, Receiver<FromProgram>) = start_chat(&first, echo(""));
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

/// A line of two megabytes goes to a program and comes back, and the window
/// still hears the next one.
///
/// Red when a chat says "Storvald's keeper of programs ended" as Claude reads a
/// large picture, or the person sends one.
#[test]
fn a_line_as_long_as_a_picture_goes_through() {
    let data: PathBuf = keeper_for("long_line");
    let window: Arc<dyn Programs> = window(&data);
    let (to_program, hears): (Sender<String>, Receiver<FromProgram>) = start_chat(&window, echo(""));
    let picture: String = "x".repeat(2 << 20);
    for line in [picture.as_str(), "after"] {
        to_program.send(line.to_string()).expect("it takes lines");
        assert!(next(&hears) == FromProgram::Line(line.to_string()), "{} bytes come back", line.len());
    }
    window.leave(true);
}

/// A window whose connection with the keeper breaks connects again, and goes on
/// with the programs that run: each hears what it is told, and the window hears
/// each line and each letter once.
///
/// Red when a chat's Claude works on with nobody to hear it, and the next
/// message starts a second one in the same conversation.
#[test]
fn programs_go_on_after_a_connection_breaks() {
    let keeper: PathBuf = keeper_for("breaks");
    let connection: Breakable = Breakable::to(&keeper, "breaks_between");
    let window: Arc<dyn Programs> = window(&connection.data);
    let (to_program, hears): (Sender<String>, Receiver<FromProgram>) = start_chat(&window, echo(""));
    let shell: ProgramStart = if cfg!(windows) { start("cmd", &["/Q", "/K", "prompt $S"]) } else { start("sh", &[]) };
    let written: Arc<Mutex<Vec<u8>>> = Arc::default();
    let console: Box<dyn Console> = window.start_on_console("terminal:1", &shell, ConsoleSize { columns: 80, lines: 24 }, written_into(&written)).expect("it starts in the keeper");
    if cfg!(windows) {
        wait("Windows' console asks where the cursor is", || text(&written).contains("\x1b[6n"));
        console.write(b"\x1b[1;1R".to_vec());
    }
    // What the shell says differs from what is typed: a console shows both.
    let say = |number: u32| console.write(if cfg!(windows) { format!("set /a {number}*1000+7\r") } else { format!("echo $(({number}*1000+7))\r") }.into_bytes());
    say(1);
    wait("the shell answers", || text(&written).contains("1007"));
    for turn in 2..4 {
        to_program.send(format!("before {turn}")).expect("it takes lines");
        assert_eq!(next(&hears), FromProgram::Line(format!("before {turn}")));
        // A connection that breaks within a second of the last is not made again.
        std::thread::sleep(Duration::from_millis(1_200));
        connection.breaks();
        wait("the window connects again", || connection.open.lock().unwrap().len() == 2);
        assert_eq!(next(&hears), FromProgram::CaughtUp, "nothing is heard again, and the program did not end");
        to_program.send(format!("after {turn}")).expect("it takes lines");
        assert_eq!(next(&hears), FromProgram::Line(format!("after {turn}")));
        say(turn);
        wait("the shell goes on", || text(&written).contains(&format!("{turn}007")));
    }
    assert_eq!(text(&written).matches("1007").count(), 1, "what it wrote before is not written again: {}", text(&written));
    assert_eq!(window.kept().len(), 2, "one chat, one terminal");
    window.leave(true);
}

/// A chat whose window hears its keeper no more lets go of its program, and the
/// program runs on: the next start finds it.
///
/// Red when letting go closes the program over the same connection, in the
/// direction that still works: its Claude works on unseen then, and the next
/// message starts a second one.
#[test]
fn a_program_outlives_a_connection_that_is_not_made_again() {
    let keeper: PathBuf = keeper_for("lost");
    let connection: Breakable = Breakable::to(&keeper, "lost_between");
    let window: Arc<dyn Programs> = window(&connection.data);
    let (to_program, hears): (Sender<String>, Receiver<FromProgram>) = start_chat(&window, echo(""));
    to_program.send("one".to_string()).expect("it takes lines");
    assert_eq!(next(&hears), FromProgram::Line("one".to_string()));
    let file: PathBuf = connection.data.join(FILE_NAME);
    let says: Vec<u8> = std::fs::read(&file).expect("it is there");
    std::fs::remove_file(&file).expect("it can go");
    connection.says_nonsense();
    assert!(matches!(next(&hears), FromProgram::Ended(why) if !why.is_empty()));
    drop(to_program);
    std::thread::sleep(Duration::from_millis(300));
    std::fs::write(&file, says).expect("it can be written");
    assert_eq!(window.kept(), [KeptRun { key: "chat:1".to_string(), has_console: false, has_ended: false }]);
    window.leave(true);
}

/// One program runs under a key: a second start goes on with the first. A
/// program that was closed and still ends says nothing in the place of the one
/// that took its key, and does not end that one.
///
/// Red when two Claudes work on one conversation, and when a chat closed and
/// opened again at once loses its new Claude.
#[test]
fn one_program_runs_under_a_key() {
    let data: PathBuf = keeper_for("one_a_key");
    let window: Arc<dyn Programs> = window(&data);
    let (_to_first, hears_first): (Sender<String>, Receiver<FromProgram>) = start_chat(&window, echo("first "));
    _to_first.send("1".to_string()).expect("it takes lines");
    assert_eq!(next(&hears_first), FromProgram::Line("first 1".to_string()));
    let (to_program, hears): (Sender<String>, Receiver<FromProgram>) = start_chat(&window, echo("second "));
    // The line once more: as new when the keeper has not read yet that it was
    // taken in, which the window says after it handed the line on.
    let again: [FromProgram; 2] = [next(&hears), next(&hears)];
    let line = || "first 1".to_string();
    assert!(again == [FromProgram::Again(line()), FromProgram::CaughtUp] || again == [FromProgram::CaughtUp, FromProgram::Line(line())], "{again:?}");
    to_program.send("2".to_string()).expect("it takes lines");
    assert_eq!(next(&hears), FromProgram::Line("first 2".to_string()));

    drop(to_program);
    wait("the keeper forgets it", || window.kept().is_empty());
    let (to_program, hears): (Sender<String>, Receiver<FromProgram>) = start_chat(&window, echo("third "));
    // The first says "late" and ends meanwhile.
    std::thread::sleep(Duration::from_millis(2_500));
    to_program.send("3".to_string()).expect("it takes lines");
    assert_eq!(next(&hears), FromProgram::Line("third 3".to_string()));
    window.leave(true);
}
