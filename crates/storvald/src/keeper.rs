//! The keeper (docs/todo-updates.md/UP6): a second process that runs the
//! programs of Storvald's terminals and chats, so they outlive the window.
//!
//! It is Storvald's own program, started as `storvald keeper <data folder>`
//! when the window starts its first terminal or chat. The window talks to it
//! over a connection on this PC alone (`keeper_link`): it starts programs
//! there, hands them what the person types, and hears what they write.
//!
//! A window that closes for an update leaves the keeper, and the new one finds
//! it (`keeper.json` in the data folder) and goes on with the same programs:
//! what a terminal wrote meanwhile, and what a chat's Claude said since its turn
//! began, wait for it. A window closed for good ends the keeper, and Windows
//! ends every program in it (`programs::end_with_storvald`). A keeper no window
//! comes back to ends after `LONGEST_ALONE`.
//!
//! Who may talk to it: the program that reads `keeper.json`, which only the
//! person can, and says the token in it first.

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::claude_code::ProgramStart;
use crate::programs::{Console, ConsoleSize, FromConsole, FromProgram, OsPrograms, Programs};

/// The word that starts a keeper: `storvald keeper <data folder>`.
pub const KEEPER: &str = "keeper";

/// The file in the data folder that says where the keeper listens.
pub const FILE_NAME: &str = "keeper.json";

/// What the window and the keeper say to each other, in which version. A
/// keeper stays the program it was started as until its last program ends, so
/// a window of a newer version may find one of an older.
pub const PROTOCOL: u32 = 1;

/// How long a keeper waits for a window to come back, with programs in it.
const LONGEST_ALONE: Duration = Duration::from_secs(60);

/// How long a keeper with no program waits for a window: the one that started
/// it connects in a moment.
const LONGEST_EMPTY: Duration = Duration::from_secs(10);

/// How much of what a terminal's program wrote last is kept for a window that
/// comes back: its screen, and lines above it.
const KEPT_OUTPUT_BYTES: usize = 1 << 20;

/// How much a connection may send before it said the token.
///
/// Needed because any program on this PC can connect, and could fill the
/// keeper's memory.
const LONGEST_HELLO: u64 = 1 << 10;

/// How much memory a part of a frame gets before its bytes are there. A longer
/// one gets more as they arrive.
const FIRST_ROOM: usize = 1 << 20;

/// What `keeper.json` says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeeperFile {
    pub port: u16,
    pub token: String,
    pub pid: u32,
    pub protocol: u32,
}

/// What the window asks of the keeper. Each is one frame (`write_frame`);
/// `Write` carries its bytes as the frame's body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum ToKeeper {
    /// The first frame of a window: the token of `keeper.json`.
    Hello { token: String, protocol: u32 },
    /// Start a program on a console of its own, known as `key` from now on.
    StartConsole { key: String, start: ProgramStart, columns: u16, lines: u16 },
    /// Hand the program `key` the body's bytes, as its keyboard does.
    Write { key: String },
    Resize { key: String, columns: u16, lines: u16 },
    /// End the program `key`, and all it started.
    Close { key: String },
    /// Start a program that takes and gives lines.
    StartPiped { key: String, start: ProgramStart },
    /// Hand the program `key` one line.
    Say { key: String, line: String },
    /// The window took in every line of `key` before the number `through`.
    Heard { key: String, through: u64 },
    /// A turn is over: the lines before the number `before` are not needed
    /// again.
    Trim { key: String, before: u64 },
    /// Keep `note` for the window that comes next: what the window knows of
    /// `key` that its lines do not say.
    Note { key: String, note: Value },
    /// Send what is kept of `key`, then what comes, as it comes. `heard`: how
    /// much of it this window took in before its connection broke, lines or a
    /// console's bytes. That is not sent again. `None`: a window that just
    /// opened.
    ///
    /// Gotcha: a keeper of Storvald 0.7.3 or older sends all of it each time.
    Attach {
        key: String,
        #[serde(default)]
        heard: Option<u64>,
    },
    /// Say which programs run.
    List,
    /// The window closes. `ends_all`: for good, and every program ends with
    /// the keeper; else the next window goes on.
    Goodbye { ends_all: bool },
}

/// What the keeper says to the window. `Wrote` carries its bytes as the
/// frame's body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "says", rename_all = "snake_case")]
pub enum FromKeeper {
    Welcome { protocol: u32, pid: u32 },
    /// Another window connected, and hears the programs from now on. The last
    /// thing this one hears.
    ///
    /// Needed so this one does not connect again: the two would take the keeper
    /// from each other without end.
    Replaced,
    /// The program `key` runs, with the id `pid` (none for one with lines).
    Started { key: String, pid: Option<u32> },
    NotStarted { key: String, why: String },
    Wrote { key: String },
    /// The program `key` has ended. Not empty: why, when that was no plain end.
    Ended { key: String, why: String },
    Line { key: String, index: u64, line: String },
    /// What is kept of `key` comes next (`Attach`). `heard`: the lines before
    /// this number a window took in already; for a console, the number of the
    /// first byte that comes.
    Attached { key: String, pid: Option<u32>, columns: u16, lines: u16, heard: u64, note: Value },
    /// All that was kept of `key` was sent.
    CaughtUp { key: String },
    /// The keeper has nothing of `key`.
    NotKept { key: String },
    /// The programs that are kept.
    Kept { programs: Vec<KeptRun> },
}

/// One program the keeper holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptRun {
    pub key: String,
    pub has_console: bool,
    pub has_ended: bool,
}

/// Writes one frame: the length of its header, its header as JSON, the length
/// of its body, its body.
pub fn write_frame<T: Serialize>(to: &mut impl Write, header: &T, body: &[u8]) -> std::io::Result<()> {
    let header: Vec<u8> = serde_json::to_vec(header).map_err(std::io::Error::other)?;
    let length = |part: usize| u32::try_from(part).map(u32::to_le_bytes).map_err(std::io::Error::other);
    let mut frame: Vec<u8> = Vec::with_capacity(8 + header.len() + body.len());
    frame.extend(length(header.len())?);
    frame.extend(&header);
    frame.extend(length(body.len())?);
    frame.extend(body);
    to.write_all(&frame)?;
    to.flush()
}

/// Reads one frame (`write_frame`), of any length.
///
/// Needed without a limit because a picture Claude reads is one line of its
/// program. A frame that is refused ends the connection, and every chat and
/// terminal with it.
///
/// Returns its header and its body; an error at the connection's end, or for
/// a frame that is none.
pub fn read_frame<T: DeserializeOwned>(from: &mut impl Read) -> std::io::Result<(T, Vec<u8>)> {
    let mut part = || -> std::io::Result<Vec<u8>> {
        let mut length: [u8; 4] = [0; 4];
        from.read_exact(&mut length)?;
        let length: usize = u32::from_le_bytes(length) as usize;
        let mut bytes: Vec<u8> = Vec::with_capacity(length.min(FIRST_ROOM));
        from.by_ref().take(length as u64).read_to_end(&mut bytes)?;
        if bytes.len() < length {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        Ok(bytes)
    };
    let header: Vec<u8> = part()?;
    let body: Vec<u8> = part()?;
    Ok((serde_json::from_slice(&header).map_err(std::io::Error::other)?, body))
}

/// A new token: 128 random bits, as hex.
fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..2).map(|part| {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u64(part);
        hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        format!("{:016x}", hasher.finish())
    }).collect()
}

/// A program in the keeper, as the threads that hear it know it.
#[derive(Clone, Debug)]
struct ProgramId {
    key: String,
    /// `KeptProgram::number`.
    number: u64,
}

/// A program in the keeper, and what is kept of it.
struct KeptProgram {
    /// Its own among all this keeper started.
    ///
    /// Needed apart from its key: a chat that is closed and opened again has the
    /// same one, while its first Claude still ends.
    number: u64,
    pid: Option<u32>,
    /// The window that hears it now: what it writes goes there at once.
    is_attached: bool,
    /// It has ended, and no window heard it yet. Not empty: why.
    ended: Option<String>,
    note: Value,
    kind: Kind,
}

enum Kind {
    Console {
        /// `None` while it starts.
        console: Option<Box<dyn Console>>,
        size: ConsoleSize,
        /// What it wrote last, `KEPT_OUTPUT_BYTES` at most.
        output: VecDeque<u8>,
        /// How many bytes it wrote in all.
        written: u64,
    },
    Piped {
        to_program: Option<Sender<String>>,
        /// The lines since the last turn was over, with their numbers.
        lines: VecDeque<(u64, String)>,
        next: u64,
        heard: u64,
    },
}

/// The keeper's state, shared by the connection's thread and the threads that
/// hear its programs.
struct Keeper {
    programs: Mutex<HashMap<String, KeptProgram>>,
    /// The window's connection, and its number. Lock it after `programs`,
    /// never before.
    window: Mutex<Option<(u64, Arc<TcpStream>)>>,
    /// Since when no window is connected. `None`: one is.
    alone_since: Mutex<Option<Instant>>,
    /// How many programs were started.
    started: AtomicU64,
    os: OsPrograms,
    /// Ends the keeper (`run`).
    end: Mutex<Sender<()>>,
}

impl Keeper {
    /// A keeper with no program and no window. `end` is told to end it.
    fn new(end: Sender<()>) -> Keeper {
        Keeper { programs: Mutex::new(HashMap::new()), window: Mutex::new(None), alone_since: Mutex::new(Some(Instant::now())), started: AtomicU64::new(0), os: OsPrograms::default(), end: Mutex::new(end) }
    }

    fn programs(&self) -> MutexGuard<'_, HashMap<String, KeptProgram>> {
        self.programs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives the program that starts as `key` its number.
    fn new_id(&self, key: String) -> ProgramId {
        ProgramId { key, number: self.started.fetch_add(1, Ordering::Relaxed) }
    }

    /// Sends `says` to the window, when one is connected. A window that cannot
    /// be written to is gone: its connection closes, which `serve` hears.
    fn send(&self, says: &FromKeeper, body: &[u8]) {
        let window = self.window.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, stream)) = window.as_ref()
            && write_frame(&mut &**stream, says, body).is_err()
        {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    /// The program `id` wrote `bytes` on its console.
    fn wrote(&self, id: &ProgramId, bytes: &[u8]) {
        let mut programs = self.programs();
        let Some(program) = kept(&mut programs, id) else { return };
        if let Kind::Console { output, written, .. } = &mut program.kind {
            *written += bytes.len() as u64;
            output.extend(bytes);
            if output.len() > KEPT_OUTPUT_BYTES {
                let cut: usize = output.len() - KEPT_OUTPUT_BYTES;
                output.drain(..cut);
                // From the start of a line: what was cut may end in the
                // middle of a sign of the terminal's.
                let line: usize = output.iter().position(|byte| *byte == b'\n').map_or(0, |at| at + 1);
                output.drain(..line);
            }
        }
        if program.is_attached {
            self.send(&FromKeeper::Wrote { key: id.key.clone() }, bytes);
        }
    }

    /// The program `id` wrote `line`.
    fn said(&self, id: &ProgramId, line: String) {
        let mut programs = self.programs();
        let Some(program) = kept(&mut programs, id) else { return };
        let is_attached: bool = program.is_attached;
        if let Kind::Piped { lines, next, .. } = &mut program.kind {
            let index: u64 = *next;
            *next += 1;
            if is_attached {
                self.send(&FromKeeper::Line { key: id.key.clone(), index, line: line.clone() }, &[]);
            }
            lines.push_back((index, line));
        }
    }

    /// The program `id` has ended, for the reason `why`.
    fn ended(&self, id: &ProgramId, why: String) {
        let mut programs = self.programs();
        let Some(program) = kept(&mut programs, id) else { return };
        if program.is_attached {
            programs.remove(&id.key);
            self.send(&FromKeeper::Ended { key: id.key.clone(), why }, &[]);
        } else {
            program.ended = Some(why);
        }
    }

    /// Carries out what the window with the number `window` asked.
    fn carry_out(self: &Arc<Keeper>, window: u64, ask: ToKeeper, body: Vec<u8>) {
        match ask {
            ToKeeper::Hello { .. } => {}
            ToKeeper::StartConsole { key, start, columns, lines } => self.start_console(key, &start, ConsoleSize { columns, lines }),
            ToKeeper::StartPiped { key, start } => self.start_piped(key, start),
            ToKeeper::Write { key } => {
                if let Some(KeptProgram { kind: Kind::Console { console: Some(console), .. }, .. }) = self.programs().get(&key) {
                    console.write(body);
                }
            }
            ToKeeper::Resize { key, columns, lines } => {
                if let Some(KeptProgram { kind: Kind::Console { console, size, .. }, .. }) = self.programs().get_mut(&key) {
                    *size = ConsoleSize { columns, lines };
                    if let Some(console) = console {
                        console.resize(*size);
                    }
                }
            }
            // Dropped, a console ends its program, and the end of its input
            // ends one with lines.
            ToKeeper::Close { key } => drop(self.programs().remove(&key)),
            ToKeeper::Say { key, line } => {
                if let Some(KeptProgram { kind: Kind::Piped { to_program: Some(to_program), .. }, .. }) = self.programs().get(&key) {
                    // An error: it has ended, which is heard by itself.
                    let _ = to_program.send(line);
                }
            }
            ToKeeper::Heard { key, through } => {
                if let Some(KeptProgram { kind: Kind::Piped { heard, .. }, .. }) = self.programs().get_mut(&key) {
                    *heard = through.max(*heard);
                }
            }
            ToKeeper::Trim { key, before } => {
                if let Some(KeptProgram { kind: Kind::Piped { lines, .. }, .. }) = self.programs().get_mut(&key) {
                    lines.retain(|(index, _)| *index >= before);
                }
            }
            ToKeeper::Note { key, note } => {
                if let Some(program) = self.programs().get_mut(&key) {
                    program.note = note;
                }
            }
            ToKeeper::Attach { key, heard } => self.attach(&key, heard),
            ToKeeper::List => {
                let programs: Vec<KeptRun> = self.programs().iter().map(|(key, program)| KeptRun { key: key.clone(), has_console: matches!(program.kind, Kind::Console { .. }), has_ended: program.ended.is_some() }).collect();
                self.send(&FromKeeper::Kept { programs }, &[]);
            }
            ToKeeper::Goodbye { ends_all: true } => self.end(),
            ToKeeper::Goodbye { ends_all: false } => self.window_left(window),
        }
    }

    fn start_console(self: &Arc<Keeper>, key: String, start: &ProgramStart, size: ConsoleSize) {
        let id: ProgramId = self.new_id(key.clone());
        // In its place before it starts: it may write at once.
        self.programs().insert(key.clone(), KeptProgram { number: id.number, pid: None, is_attached: true, ended: None, note: Value::Null, kind: Kind::Console { console: None, size, output: VecDeque::new(), written: 0 } });
        let (keeper, heard): (Arc<Keeper>, ProgramId) = (self.clone(), id);
        let hear = Box::new(move |said: FromConsole| match said {
            FromConsole::Wrote(bytes) => keeper.wrote(&heard, &bytes),
            FromConsole::Ended(why) => keeper.ended(&heard, why),
        });
        match self.os.start_on_console(&key, start, size, hear) {
            Ok(started) => {
                let pid: u32 = started.pid();
                let mut programs = self.programs();
                if let Some(KeptProgram { pid: kept_pid, kind: Kind::Console { console, .. }, .. }) = programs.get_mut(&key) {
                    (*kept_pid, *console) = (Some(pid), Some(started));
                }
                self.send(&FromKeeper::Started { key, pid: Some(pid) }, &[]);
            }
            Err(why) => {
                self.programs().remove(&key);
                self.send(&FromKeeper::NotStarted { key, why }, &[]);
            }
        }
    }

    /// Starts `start` as `key`. When a program runs under that key, the window
    /// goes on with that one, as after `Attach`, and `start` does not run.
    ///
    /// Needed because two Claudes in one conversation change the same files, and
    /// the window shows what both say as one.
    fn start_piped(self: &Arc<Keeper>, key: String, start: ProgramStart) {
        let is_running: bool = self.programs().get(&key).is_some_and(|program| program.ended.is_none());
        if is_running {
            self.attach(&key, None);
            self.send(&FromKeeper::Started { key, pid: None }, &[]);
            return;
        }
        let id: ProgramId = self.new_id(key.clone());
        self.programs().insert(key.clone(), KeptProgram { number: id.number, pid: None, is_attached: true, ended: None, note: Value::Null, kind: Kind::Piped { to_program: None, lines: VecDeque::new(), next: 0, heard: 0 } });
        let (keeper, heard): (Arc<Keeper>, ProgramId) = (self.clone(), id);
        let hear = Box::new(move |said: FromProgram| match said {
            FromProgram::Line(line) | FromProgram::Again(line) => keeper.said(&heard, line),
            FromProgram::CaughtUp => {}
            FromProgram::Ended(why) => keeper.ended(&heard, why),
        });
        let sender: Sender<String> = self.os.start_piped(&key, start, hear);
        if let Some(KeptProgram { kind: Kind::Piped { to_program, .. }, .. }) = self.programs().get_mut(&key) {
            *to_program = Some(sender);
        }
        self.send(&FromKeeper::Started { key, pid: None }, &[]);
    }

    /// Sends the window what is kept of `key`, but the `already` lines or bytes
    /// it took in before its connection broke, and what comes from now on.
    fn attach(&self, key: &str, already: Option<u64>) {
        let already: u64 = already.unwrap_or_default();
        let mut programs = self.programs();
        let Some(program) = programs.get_mut(key) else {
            drop(programs);
            self.send(&FromKeeper::NotKept { key: key.to_string() }, &[]);
            return;
        };
        program.is_attached = true;
        let (size, heard): (ConsoleSize, u64) = match &program.kind {
            Kind::Console { size, output, written, .. } => (*size, already.max(written - output.len() as u64)),
            Kind::Piped { heard, .. } => (ConsoleSize { columns: 0, lines: 0 }, *heard),
        };
        self.send(&FromKeeper::Attached { key: key.to_string(), pid: program.pid, columns: size.columns, lines: size.lines, heard, note: program.note.clone() }, &[]);
        let caught_up: FromKeeper = FromKeeper::CaughtUp { key: key.to_string() };
        match &program.kind {
            Kind::Console { output, written, .. } => {
                let sent_before: u64 = heard - (written - output.len() as u64);
                let bytes: Vec<u8> = output.iter().copied().skip(sent_before as usize).collect();
                self.send(&FromKeeper::Wrote { key: key.to_string() }, &bytes);
                self.send(&caught_up, &[]);
            }
            // The lines a window took in, then that they were all sent again,
            // then those that came while no window heard.
            Kind::Piped { lines, .. } => {
                let send = |(index, line): &(u64, String)| self.send(&FromKeeper::Line { key: key.to_string(), index: *index, line: line.clone() }, &[]);
                let wanted = || lines.iter().filter(|(index, _)| *index >= already);
                wanted().filter(|(index, _)| *index < heard).for_each(send);
                self.send(&caught_up, &[]);
                wanted().filter(|(index, _)| *index >= heard).for_each(send);
            }
        }
        if let Some(why) = program.ended.take() {
            programs.remove(key);
            self.send(&FromKeeper::Ended { key: key.to_string(), why }, &[]);
        }
    }

    /// The window with the number `window` left. What its programs write waits
    /// for the next.
    ///
    /// Does nothing when another window took its place: each has a thread of its
    /// own, so the next one can be here before the last word of this one is read.
    /// Needed so that one hears its programs: after an update its chats and
    /// terminals would show nothing more.
    fn window_left(&self, window: u64) {
        let mut connected = self.window.lock().unwrap_or_else(PoisonError::into_inner);
        if connected.as_ref().is_none_or(|(number, _)| *number != window) {
            return;
        }
        *connected = None;
        drop(connected);
        *self.alone_since.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        for program in self.programs().values_mut() {
            program.is_attached = false;
        }
    }

    /// Has `run` return, and with it the keeper's process end.
    fn end(&self) {
        // An error: it is ending already.
        let _ = self.end.lock().unwrap_or_else(PoisonError::into_inner).send(());
    }

    /// Whether the keeper has waited long enough for a window.
    fn is_done(&self) -> bool {
        let Some(since) = *self.alone_since.lock().unwrap_or_else(PoisonError::into_inner) else { return false };
        let is_any_running: bool = self.programs().values().any(|program| program.ended.is_none());
        since.elapsed() > if is_any_running { LONGEST_ALONE } else { LONGEST_EMPTY }
    }
}

/// The program `id` in `programs`; `None` once it was closed, also when another
/// one has its key since.
fn kept<'a>(programs: &'a mut HashMap<String, KeptProgram>, id: &ProgramId) -> Option<&'a mut KeptProgram> {
    programs.get_mut(&id.key).filter(|program| program.number == id.number)
}

/// Runs a keeper for the window whose data is in `data`, until the window
/// closes for good, or no window comes back. Its programs end as it returns:
/// in its own process, with it (`programs::end_with_storvald`).
///
/// Returns why it could not begin.
pub fn run(data: &Path) -> Result<(), String> {
    let listener: TcpListener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("no place to listen: {e}"))?;
    let port: u16 = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token: String = new_token();
    let file: KeeperFile = KeeperFile { port, token: token.clone(), pid: std::process::id(), protocol: PROTOCOL };
    let (end, ends): (Sender<()>, Receiver<()>) = mpsc::channel();
    let keeper: Arc<Keeper> = Arc::new(Keeper::new(end));
    let watch: Arc<Keeper> = keeper.clone();
    std::thread::Builder::new().name("storvald-keeper-alone".to_string()).spawn(move || {
        while !watch.is_done() {
            std::thread::sleep(Duration::from_millis(500));
        }
        watch.end();
    }).map_err(|e| e.to_string())?;
    let welcome: Arc<Keeper> = keeper.clone();
    std::thread::Builder::new().name("storvald-keeper-listen".to_string()).spawn(move || {
        for (window, stream) in (1..).zip(listener.incoming().filter_map(Result::ok)) {
            let (keeper, token): (Arc<Keeper>, String) = (welcome.clone(), token.clone());
            // An error: the OS has no thread to give, and this window is not
            // heard; it tries again.
            let _ = std::thread::Builder::new().name("storvald-keeper-window".to_string()).spawn(move || serve(&keeper, stream, &token, window));
        }
    }).map_err(|e| e.to_string())?;
    // Written once the keeper listens: a window that reads it connects at once.
    crate::settings::write_whole(&data.join(FILE_NAME), &file)?;
    // An error: every sender is gone, which ends it too.
    let _ = ends.recv();
    keeper.programs().clear();
    if let Some((_, window)) = keeper.window.lock().unwrap_or_else(PoisonError::into_inner).take() {
        let _ = window.shutdown(std::net::Shutdown::Both);
    }
    // Only its own: a newer keeper may have written its own since.
    let path: std::path::PathBuf = data.join(FILE_NAME);
    if std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice::<KeeperFile>(&bytes).ok()).is_some_and(|kept| kept.pid == file.pid && kept.port == file.port) {
        let _ = std::fs::remove_file(&path);
    }
    Ok(())
}

/// Hears the window on `stream` until it leaves. A window that does not say
/// the token first is not heard.
fn serve(keeper: &Arc<Keeper>, stream: TcpStream, token: &str, window: u64) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    match read_frame::<ToKeeper>(&mut (&stream).take(LONGEST_HELLO)) {
        Ok((ToKeeper::Hello { token: said, .. }, _)) if said == token => {}
        _ => return,
    }
    let _ = stream.set_read_timeout(None);
    let stream: Arc<TcpStream> = Arc::new(stream);
    let before: Option<(u64, Arc<TcpStream>)> = keeper.window.lock().unwrap_or_else(PoisonError::into_inner).replace((window, stream.clone()));
    // The window before this one, if it is still there, hears no more.
    if let Some((_, before)) = before {
        // One that hangs reads nothing, and would hold up this window.
        let _ = before.set_write_timeout(Some(Duration::from_secs(1)));
        let _ = write_frame(&mut &*before, &FromKeeper::Replaced, &[]);
        let _ = before.shutdown(std::net::Shutdown::Both);
    }
    *keeper.alone_since.lock().unwrap_or_else(PoisonError::into_inner) = None;
    for program in keeper.programs().values_mut() {
        program.is_attached = false;
    }
    keeper.send(&FromKeeper::Welcome { protocol: PROTOCOL, pid: std::process::id() }, &[]);
    while let Ok((ask, body)) = read_frame::<ToKeeper>(&mut &*stream) {
        keeper.carry_out(window, ask, body);
    }
    keeper.window_left(window);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_comes_back_as_it_was_sent() {
        let mut wire: Vec<u8> = Vec::new();
        let ask: ToKeeper = ToKeeper::Write { key: "terminal:3".to_string() };
        write_frame(&mut wire, &ask, b"ls\r").expect("it is written");
        write_frame(&mut wire, &ToKeeper::List, &[]).expect("it is written");
        let mut from: &[u8] = &wire;
        assert_eq!(read_frame::<ToKeeper>(&mut from).expect("a frame"), (ask, b"ls\r".to_vec()));
        assert_eq!(read_frame::<ToKeeper>(&mut from).expect("a frame"), (ToKeeper::List, Vec::new()));
        assert!(read_frame::<ToKeeper>(&mut from).is_err(), "the end");
        let mut huge: &[u8] = &[0xFF, 0xFF, 0xFF, 0x7F];
        assert!(read_frame::<ToKeeper>(&mut huge).is_err(), "it ends before its length");
    }

    /// A window of Storvald 0.7.3 or older asks without `heard`: it is heard as
    /// one that just opened.
    #[test]
    fn an_older_window_can_attach() {
        let asked: ToKeeper = serde_json::from_str(r#"{"ask":"attach","key":"chat:1"}"#).expect("it is heard");
        assert_eq!(asked, ToKeeper::Attach { key: "chat:1".to_string(), heard: None });
    }

    /// The next window is connected as the keeper reads the last word of the one
    /// before it: it stays the one that hears the programs.
    ///
    /// Red when chats and terminals show nothing more after an update.
    #[test]
    fn a_window_that_leaves_late_takes_no_other_with_it() {
        let listener: TcpListener = TcpListener::bind(("127.0.0.1", 0)).expect("a place to listen");
        let next: TcpStream = TcpStream::connect(listener.local_addr().expect("it has one")).expect("it listens");
        let keeper: Arc<Keeper> = Arc::new(Keeper::new(std::sync::mpsc::channel().0));
        *keeper.window.lock().expect("no panic") = Some((2, Arc::new(next)));
        *keeper.alone_since.lock().expect("no panic") = None;
        let is_heard = || keeper.window.lock().expect("no panic").is_some() && keeper.alone_since.lock().expect("no panic").is_none();
        keeper.carry_out(1, ToKeeper::Goodbye { ends_all: false }, Vec::new());
        assert!(is_heard(), "window 1 is gone already");
        keeper.carry_out(2, ToKeeper::Goodbye { ends_all: false }, Vec::new());
        assert!(!is_heard(), "window 2 left");
    }

    #[test]
    fn two_tokens_differ() {
        let (one, two): (String, String) = (new_token(), new_token());
        assert_eq!(one.len(), 32);
        assert_ne!(one, two);
    }
}
