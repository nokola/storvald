//! The program live code runs in, seen from Rinko: starts it, and talks to it.

use std::io::{self, Read};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rinko_player::encode::{read_frame, write_frame};
use rinko_player::message::{Change, FromPlayer, ToPlayer, WHERE, greeting};

/// A player that runs.
pub struct Player {
    to: TcpStream,
    /// Shared with the thread that waits for its end.
    child: Arc<Mutex<Child>>,
}

/// What a player says, and that it is gone.
#[derive(Debug)]
pub enum Said {
    Message(FromPlayer),
    /// The process ended: nothing else comes.
    Ended(ExitStatus),
}

/// A program that has not said hello by then never will.
const TIME_TO_START: Duration = Duration::from_secs(20);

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
        let stream: TcpStream = match accept(&listener, &mut child, &word) {
            Ok(stream) => stream,
            Err(why) => {
                _ = child.kill();
                return Err(why);
            }
        };
        let mut from: TcpStream = stream.try_clone()?;
        let child: Arc<Mutex<Child>> = Arc::new(Mutex::new(child));
        let watched: Arc<Mutex<Child>> = child.clone();
        thread::Builder::new().name("player".into()).spawn(move || {
            while let Ok(Some(message)) = read_frame::<FromPlayer>(&mut from) {
                on_said(Said::Message(message));
            }
            // The connection ends a moment before the process does.
            loop {
                if let Ok(Some(status)) = watched.lock().unwrap().try_wait() {
                    return on_said(Said::Ended(status));
                }
                thread::sleep(Duration::from_millis(5));
            }
        })?;
        Ok(Player { to: stream, child })
    }

    /// What the program prints, where `command` had it piped. The second call
    /// gives nothing.
    pub fn take_output(&mut self) -> (Option<ChildStdout>, Option<ChildStderr>) {
        let mut child = self.child.lock().unwrap();
        (child.stdout.take(), child.stderr.take())
    }

    /// An error means that the player is gone: `Said::Ended` tells how.
    pub fn send(&mut self, message: &ToPlayer) -> io::Result<()> {
        write_frame(&mut self.to, message)
    }

    pub fn change(&mut self, change: Change) -> io::Result<()> {
        self.send(&ToPlayer::Change(change))
    }

    /// Ends the program: asks first, then insists.
    pub fn end(mut self) {
        let _ = self.send(&ToPlayer::Quit);
        let asked: Instant = Instant::now();
        while asked.elapsed() < Duration::from_secs(1) {
            if !matches!(self.child.lock().unwrap().try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let _ = self.child.lock().unwrap().kill();
    }
}

impl Drop for Player {
    /// A program must not stay behind when Rinko ends by a panic.
    fn drop(&mut self) {
        let _ = self.to.shutdown(std::net::Shutdown::Both);
    }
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

/// The player's command, in the project's folder: programs find their files
/// from there with `cargo run`.
pub fn command(program: &Path, folder: &Path, args: &[String]) -> Command {
    let mut command = Command::new(program);
    command.current_dir(folder).args(args);
    command
}

fn secret_word() -> String {
    use std::hash::{BuildHasher, RandomState};
    // Each has keys of its own from the system.
    (0..2).map(|at: u8| format!("{:016x}", RandomState::new().hash_one(at))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_of_another_version_is_told_from_a_stranger() {
        assert!(is_player(&greeting("word"), "word").unwrap());
        assert!(!is_player("GET / HTTP/1.1\r\n", "word").unwrap());
        assert!(!is_player(&greeting("guess"), "word").unwrap());
        assert!(is_player("rinko 00000001 word\n", "word").unwrap_err().to_string().contains("another `rinko-player`"));
    }
}
