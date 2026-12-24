//! The programs that tests run in.

use std::borrow::Cow;
use std::io::{self, PipeReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rinko_player::encode::write_frame;
use rinko_player::message::{Change, FromPlayer, ToPlayer, end_of_output};

use crate::player::{Frame, Player, Said};

/// How long a new player may take to put the code in its place.
const TIME_TO_START: Duration = Duration::from_secs(60);

/// What a test printed comes on another way than its end, and may be later.
const TIME_TO_PRINT: Duration = Duration::from_secs(5);

/// How often one that waits looks whether the round is over.
const TIME_TO_LOOK: Duration = Duration::from_millis(50);

/// How a program's players start.
#[derive(Clone, PartialEq)]
pub struct Place {
    pub player: PathBuf,
    /// The package's folder, where cargo runs its tests.
    pub folder: PathBuf,
    pub env: Vec<(String, String)>,
}

/// Each change as the bytes that a player reads.
pub fn frames_of(changes: Vec<Change>) -> Vec<Frame> {
    let frame = |change: Change| {
        let mut frame: Vec<u8> = Vec::new();
        write_frame(&mut frame, &ToPlayer::Change(change)).expect("memory takes all that is written to it");
        Frame::new(frame)
    };
    changes.into_iter().map(frame).collect()
}

/// A player with a program's code in it. No test has run there.
pub struct NewPlayer {
    pub player: TestPlayer,
    pub voice: Voice,
}

/// What a player says. At first it waits here.
pub struct Voice {
    said: Receiver<Said>,
    listener: Arc<Mutex<Listener>>,
}

type Listener = Box<dyn FnMut(Said) + Send>;

impl Voice {
    /// `on_said` hears it from now on, and first what waits.
    pub fn go_to(self, mut on_said: impl FnMut(Said) + Send + 'static) {
        let mut listener = self.listener.lock().unwrap();
        self.said.try_iter().for_each(&mut on_said);
        *listener = Box::new(on_said);
    }
}

impl NewPlayer {
    /// `is_over`: nobody needs it any more.
    pub fn start(place: &Place, frames: &[Frame], is_over: &dyn Fn() -> bool) -> Result<NewPlayer, String> {
        let words = |why: io::Error| why.to_string();
        let Place { player, folder, env } = place;
        // One pipe for both, as a terminal has them: in the order of the
        // program.
        let (from, to) = io::pipe().map_err(words)?;
        let mut command = Command::new(player);
        command.current_dir(folder).envs(env.iter().cloned()).stdin(Stdio::null()).stdout(to.try_clone().map_err(words)?).stderr(to);
        let (say, said) = mpsc::channel();
        let listener: Arc<Mutex<Listener>> = Arc::new(Mutex::new(Box::new(move |one| _ = say.send(one))));
        let hears: Arc<Mutex<Listener>> = listener.clone();
        let player: Player = Player::start(command, move |one| hears.lock().unwrap()(one)).map_err(words)?;
        let mut started = NewPlayer { player: TestPlayer { player: Some(player), printed: Printed::read(from) }, voice: Voice { said, listener } };
        started.put_in(frames, is_over)?;
        Ok(started)
    }

    /// Puts more code in. After an error it is of no use.
    pub fn put_in(&mut self, frames: &[Frame], is_over: &dyn Fn() -> bool) -> Result<(), String> {
        for frame in frames {
            self.player.player.as_mut().ok_or("its player has ended")?.send_frame(frame.clone()).map_err(|why| why.to_string())?;
            let started: Instant = Instant::now();
            loop {
                match self.voice.said.recv_timeout(TIME_TO_LOOK) {
                    Ok(Said::Message(FromPlayer::Applied { why_not: None, .. })) => break,
                    Ok(Said::Message(FromPlayer::Applied { why_not: Some(why), .. })) => return Err(why),
                    Err(RecvTimeoutError::Timeout) if started.elapsed() < TIME_TO_START && !is_over() => {}
                    other => return Err(format!("its player says {other:?}")),
                }
            }
        }
        Ok(())
    }
}

/// A player that runs tests. It ends when this is dropped.
pub struct TestPlayer {
    /// `None` only while it is dropped.
    player: Option<Player>,
    printed: Arc<Printed>,
}

impl TestPlayer {
    pub fn send(&mut self, message: &ToPlayer) {
        // An error: it is gone, and `Said::Ended` is on its way.
        _ = self.player.as_mut().map(|player| player.send(message));
    }

    // ---- what it prints itself, all tests together

    /// How many bytes.
    pub fn printed_count(&self) -> usize {
        self.printed.bytes().0.len()
    }

    /// What it printed after the first `before` bytes, until the test with this
    /// number was over.
    pub fn printed_until_end_of(&self, number: u32, before: usize) -> String {
        self.printed.until(&end_of_output(number), before, TIME_TO_PRINT)
    }

    pub fn printed_since(&self, before: usize) -> String {
        in_words(&self.printed.bytes().0[before..])
    }

    /// All of it, once the program is gone. One that it started may hold the
    /// pipe open: not for long, then.
    pub fn printed_to_the_end(&self) -> String {
        self.printed.all(Duration::from_millis(500))
    }
}

impl Drop for TestPlayer {
    fn drop(&mut self) {
        if let Some(player) = self.player.take() {
            player.kill();
        }
    }
}

/// What a player printed.
#[derive(Default)]
struct Printed {
    /// The bytes, and whether they are the last ones.
    bytes: Mutex<(Vec<u8>, bool)>,
    more: Condvar,
}

impl Printed {
    fn read(mut from: PipeReader) -> Arc<Printed> {
        let printed: Arc<Printed> = Arc::default();
        let to: Arc<Printed> = printed.clone();
        std::thread::spawn(move || {
            let mut part: Vec<u8> = vec![0; 1 << 16];
            while let Ok(count) = from.read(&mut part) {
                let mut bytes = to.bytes.lock().unwrap();
                bytes.0.extend_from_slice(&part[..count]);
                bytes.1 = count == 0;
                to.more.notify_all();
                if count == 0 {
                    break;
                }
            }
        });
        printed
    }

    /// The text behind the first `before` bytes that stands before `end`. Waits
    /// for it that long.
    fn until(&self, end: &str, before: usize, limit: Duration) -> String {
        let end: &[u8] = end.as_bytes();
        let place = |bytes: &[u8]| bytes[before..].windows(end.len()).position(|part| part == end);
        let (bytes, _) = self.more.wait_timeout_while(self.bytes(), limit, |(bytes, is_all)| !*is_all && place(bytes).is_none()).unwrap();
        let length: usize = place(&bytes.0).unwrap_or(bytes.0.len() - before);
        in_words(&bytes.0[before..before + length])
    }

    /// Waits that long for the last of them.
    fn all(&self, limit: Duration) -> String {
        let (bytes, _) = self.more.wait_timeout_while(self.bytes(), limit, |(_, is_all)| !*is_all).unwrap();
        in_words(&bytes.0)
    }

    fn bytes(&self) -> MutexGuard<'_, (Vec<u8>, bool)> {
        self.bytes.lock().unwrap()
    }
}

/// Without the ends of the tests that ran beside.
fn in_words(printed: &[u8]) -> String {
    let text: Cow<'_, str> = String::from_utf8_lossy(printed);
    let is_end = |part: &str| part.strip_prefix("the end of ").is_some_and(|number| number.parse::<u32>().is_ok());
    text.split('\u{1}').filter(|part| !is_end(part)).collect()
}
