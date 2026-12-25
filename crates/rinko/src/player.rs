//! The program live code runs in, seen from Rinko: starts it, and talks to it.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::ops::RangeInclusive;
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rinko_player::encode::{read_frame, write_frame};
use rinko_player::message::{self, Change, FromPlayer, ToPlayer, WHERE, greeting};
use rinko_player::name::without_marks;
use rinko_talk::{Call, Panic};

/// A message as the bytes that `write_frame` made of it. Shared, because the
/// players of a round of tests all get the same code.
pub type Frame = Arc<Vec<u8>>;

/// A player that runs.
pub struct Player {
    /// To the thread that writes to it.
    frames: Sender<Frame>,
    connection: Arc<TcpStream>,
    /// Shared with the thread that waits for its end.
    child: Arc<Mutex<Child>>,
}

/// What a player says, and that it is gone.
#[derive(Debug)]
pub enum Said {
    Message(FromPlayer),
    /// The connection with it is gone, and it runs on. It is ended, and `Ended`
    /// comes next.
    Cut,
    /// The process ended: nothing else comes.
    Ended(ExitStatus),
}

/// A program that has not said hello by then never will.
const TIME_TO_START: Duration = Duration::from_secs(20);

/// How long a program whose connection is gone may take to end by itself: one
/// with a window saves meanwhile what its user made.
const TIME_TO_END: Duration = Duration::from_secs(3);

impl Player {
    /// Starts the program. `command`: with the player's path, and whatever
    /// arguments, folder and environment the program shall have.
    ///
    /// `on_said` runs on another thread.
    pub fn start(mut command: Command, mut on_said: impl FnMut(Said) + Send + 'static) -> io::Result<Player> {
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let word: String = secret_word();
        command.env(WHERE, format!("{}:{word}", listener.local_addr()?.port()));
        let mut child: Child = command.spawn()?;
        let connection: Arc<TcpStream> = match accept(&listener, &mut child, &word) {
            Ok(stream) => Arc::new(stream),
            Err(why) => {
                _ = child.kill();
                let words: String = last_words(&mut child);
                return Err(if words.is_empty() { why } else { io::Error::other(format!("{why}\n{words}")) });
            }
        };
        let (from, to): (Arc<TcpStream>, Arc<TcpStream>) = (connection.clone(), connection.clone());
        let child: Arc<Mutex<Child>> = Arc::new(Mutex::new(child));
        let watched: Arc<Mutex<Child>> = child.clone();
        thread::Builder::new().name("player".into()).spawn(move || {
            while let Ok(Some(message)) = read_frame::<FromPlayer>(&mut &*from) {
                on_said(Said::Message(message));
            }
            // It ends a moment before the process does.
            let gone: Instant = Instant::now();
            let mut is_cut: bool = false;
            loop {
                let mut child = watched.lock().unwrap();
                if let Ok(Some(status)) = child.try_wait() {
                    return on_said(Said::Ended(status));
                }
                if !is_cut && gone.elapsed() > TIME_TO_END {
                    is_cut = true;
                    _ = child.kill();
                    on_said(Said::Cut);
                }
                drop(child);
                thread::sleep(Duration::from_millis(5));
            }
        })?;
        // On a thread, because a program that stands still reads nothing: whoever
        // sends would stand still too.
        let (frames, waiting) = mpsc::channel::<Frame>();
        thread::Builder::new().name("to player".into()).spawn(move || waiting.into_iter().all(|frame| (&*to).write_all(&frame).is_ok()))?;
        Ok(Player { frames, connection, child })
    }

    /// What the program prints, where `command` had it piped. The second call
    /// gives nothing.
    pub fn take_output(&mut self) -> (Option<ChildStdout>, Option<ChildStderr>) {
        let mut child = self.child.lock().unwrap();
        (child.stdout.take(), child.stderr.take())
    }

    /// Returns at once. An error means that the player is gone: `Said::Ended`
    /// tells how.
    pub fn send(&mut self, message: &ToPlayer) -> io::Result<()> {
        let mut frame: Vec<u8> = Vec::new();
        write_frame(&mut frame, message)?;
        self.send_frame(Frame::new(frame))
    }

    /// `send` for a message that is written already.
    pub fn send_frame(&mut self, frame: Frame) -> io::Result<()> {
        self.frames.send(frame).map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    pub fn change(&mut self, change: Change) -> io::Result<()> {
        self.send(&ToPlayer::Change(change))
    }

    /// Ends a program that has nothing to save, or stands still: asks first, then
    /// insists.
    pub fn end(self) {
        self.end_within(Duration::from_secs(1));
    }

    /// `end`, with `longest` before it insists: the program saves meanwhile what
    /// its user made.
    pub fn end_within(mut self, longest: Duration) {
        let _ = self.send(&ToPlayer::Quit);
        let asked: Instant = Instant::now();
        while asked.elapsed() < longest {
            if !matches!(self.child.lock().unwrap().try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        self.kill();
    }

    /// Ends the program at once.
    pub fn kill(self) {
        let _ = self.child.lock().unwrap().kill();
    }
}

impl Drop for Player {
    /// A program must not stay behind when Rinko ends by a panic.
    fn drop(&mut self) {
        let _ = self.connection.shutdown(std::net::Shutdown::Both);
    }
}

/// The code that a program ended with. `None`: it crashed.
pub fn code_of(status: ExitStatus) -> Option<i32> {
    // Windows says by such codes what went wrong: a breakpoint, and its errors.
    const CRASHED: [RangeInclusive<u32>; 2] = [0x8000_0003..=0x8000_0003, 0xC000_0000..=0xCFFF_FFFF];
    status.code().filter(|code| !cfg!(windows) || CRASHED.iter().all(|crashed| !crashed.contains(&code.cast_unsigned())))
}

/// What a program that has ended wrote as errors, where its command had them
/// piped.
fn last_words(child: &mut Child) -> String {
    let Some(mut errors) = child.stderr.take() else { return String::new() };
    let (to, parts) = mpsc::channel::<Vec<u8>>();
    // On a thread of its own, because a program that this one started can hold
    // the pipe open. What was written until then counts all the same.
    thread::spawn(move || {
        let mut part: [u8; 4096] = [0; 4096];
        while let Ok(count @ 1..) = errors.read(&mut part)
            && to.send(part[..count].to_vec()).is_ok()
        {}
    });
    let until: Instant = Instant::now() + Duration::from_secs(1);
    let mut words: Vec<u8> = Vec::new();
    while let Ok(part) = parts.recv_timeout(until.saturating_duration_since(Instant::now())) {
        words.extend(part);
    }
    String::from_utf8_lossy(&words).trim().to_string()
}

/// Waits for the player to call. Anything else on this computer that finds
/// the port doesn't know the word.
fn accept(listener: &TcpListener, child: &mut Child, word: &str) -> io::Result<TcpStream> {
    listener.set_nonblocking(true)?;
    let started: Instant = Instant::now();
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false)?;
                stream.set_nodelay(true)?;
                stream.set_read_timeout(Some(TIME_TO_START))?;
                let mut said: Vec<u8> = vec![0; greeting(word).len()];
                let is_whole: bool = stream.read_exact(&mut said).is_ok();
                stream.set_read_timeout(None)?;
                if is_whole && is_player(&String::from_utf8_lossy(&said), word)? {
                    return Ok(stream);
                }
            }
            Err(why) if why.kind() == io::ErrorKind::WouldBlock => {}
            Err(why) => return Err(why),
        }
        if let Some(status) = child.try_wait()? {
            return Err(io::Error::other(format!("the program ended before it started: {status}")));
        }
        if started.elapsed() > TIME_TO_START {
            return Err(io::Error::other("the program did not answer"));
        }
        thread::sleep(Duration::from_millis(2));
    }
}

/// Whether the program Rinko started said this, and not a stranger. An error:
/// it did, and is of another version.
fn is_player(said: &str, word: &str) -> io::Result<bool> {
    let knows_word: bool = said.starts_with("rinko ") && said.trim_end().ends_with(word);
    match knows_word && said != greeting(word) {
        true => Err(io::Error::other("the program holds another `rinko-player` than this Rinko can talk to: update the older one of the two")),
        false => Ok(knows_word),
    }
}

/// What the player says of a panic, as Rinko tells of it.
pub fn panic_of(said: message::Panic) -> Panic {
    let calls: Vec<Call> = said.calls.into_iter().map(|(name, file, line)| Call { name, file: file.into(), line }).collect();
    Panic { message: said.message, file: said.file.into(), line: said.line, calls }
}

/// Has the calls of a panic by the names a person knows. Only after
/// `move_to_lines_now`, which finds the functions by their whole names.
pub fn drop_marks(panic: &mut Panic) {
    panic.calls.iter_mut().for_each(|call| call.name = without_marks(&call.name));
}

/// The environment variable with the file of the Rinko that runs a program, as
/// `CARGO` has cargo's. It is called as `program::start` says, with `rinko` for
/// its first word: the file may be another program with Rinko in it.
pub const RINKO: &str = "RINKO";

/// The player's command, in the project's folder: programs find their files
/// from there with `cargo run`.
pub fn command(program: &Path, folder: &Path, args: &[String]) -> Command {
    let mut command = Command::new(program);
    command.current_dir(folder).args(args);
    command
}

pub(crate) fn secret_word() -> String {
    use std::hash::{BuildHasher, RandomState};
    // Each has keys of its own from the system.
    (0..2).map(|at: u8| format!("{:016x}", RandomState::new().hash_one(at))).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// Where the program of the test below writes what it saves.
    const SAVES_TO: &str = "RINKO_TEST_SAVES_TO";

    /// No test of its own: the program that the test below starts, with a
    /// window's frames, which takes a while to save.
    #[test]
    fn a_program_that_saves() {
        let Some(file) = std::env::var_os(SAVES_TO) else { return };
        let player = rinko_player::connect().expect("the test listens");
        player.on_waiting(|| {});
        while !player.apply_waiting().shall_quit {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(1500));
        std::fs::write(file, "saved").expect("the disk has room");
        std::process::exit(0);
    }

    /// Red when the end of the session kills a program that still saves.
    #[test]
    fn a_program_has_time_to_save_at_the_end() {
        let file: PathBuf = std::env::temp_dir().join(format!("rinko_saved_{}.txt", std::process::id()));
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "player::tests::a_program_that_saves"]).env(SAVES_TO, &file).stdout(std::process::Stdio::null());
        let player: Player = Player::start(command, |_| {}).unwrap();
        player.end_within(crate::session::TIME_TO_SAVE);
        let saved = std::fs::read_to_string(&file);
        _ = std::fs::remove_file(&file);
        assert_eq!(saved.unwrap_or_default(), "saved");
    }

    /// Ends before it says hello, as a program that can't run here does.
    #[test]
    fn a_program_that_never_starts_says_why() {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.arg("--no-such-option").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
        let why: String = Player::start(command, |_| {}).err().expect("it can't start").to_string();
        assert!(why.starts_with("the program ended before it started: ") && why.contains("no-such-option"), "{why}");
    }

    /// Red when nobody hears why a program did not start, because another one
    /// that it had started holds its output open.
    #[test]
    fn what_a_program_wrote_counts_while_its_output_is_held_open() {
        const FAILS: &str = "RINKO_TEST_FAILS";
        if std::env::var_os(FAILS).is_some() {
            // The program, which is this test again.
            let mut goes_on: Command = if cfg!(windows) { Command::new("ping") } else { Command::new("sleep") };
            goes_on.args(if cfg!(windows) { &["-n", "10", "127.0.0.1"][..] } else { &["9"] }).stdout(std::process::Stdio::null());
            goes_on.spawn().unwrap();
            eprintln!("no graphics card");
            std::process::exit(3);
        }
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "player::tests::what_a_program_wrote_counts_while_its_output_is_held_open", "--nocapture"]).env(FAILS, "1");
        command.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
        let why: String = Player::start(command, |_| {}).err().expect("it ends").to_string();
        assert!(why.contains("no graphics card"), "{why}");
    }

    #[test]
    fn a_player_of_another_version_is_told_from_a_stranger() {
        assert!(is_player(&greeting("word"), "word").unwrap());
        assert!(!is_player("GET / HTTP/1.1\r\n", "word").unwrap());
        assert!(!is_player(&greeting("guess"), "word").unwrap());
        assert!(is_player("rinko 00000001 word\n", "word").unwrap_err().to_string().contains("another `rinko-player`"));
    }
}
