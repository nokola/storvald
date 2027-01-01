//! The window's side of the keeper (`keeper`): Storvald's terminals and chats
//! run their programs there, and a window after a restart finds them again.
//!
//! `KeptPrograms` is the window's `Programs`. What starts a program goes to the
//! keeper; the rest is this PC's own (`OsPrograms`). The keeper starts with the
//! first program, as `storvald keeper <data folder>`, and is found again by
//! `keeper.json` in that folder.
//!
//! A chat's lines are counted: the keeper hears each one the window took in
//! (`ToKeeper::Heard`). The next window hears those again, as
//! `FromProgram::Again`, to know where Claude is, and writes none of them a
//! second time.
//!
//! A connection that breaks is made again, to the same keeper, and each program
//! goes on where the window stopped hearing it (`Link::connect_again`).

use std::collections::HashMap;
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::claude_code::{LiveSession, ProgramStart};
use crate::keeper::{FILE_NAME, FromKeeper, KEEPER, KeeperFile, KeptRun, PROTOCOL, ToKeeper, read_frame, write_frame};
use crate::live_program::RinkoPlaces;
use crate::needed::Needed;
use crate::programs::{Console, ConsoleSize, FromConsole, FromProgram, HearConsole, HearProgram, OsPrograms, Programs};

/// How long a window waits for the keeper's answer.
const LONGEST_ANSWER: Duration = Duration::from_secs(10);

/// How long a keeper may take to start and say where it listens. On a PC that
/// is busy, the one of a Storvald that runs live takes ten seconds.
const LONGEST_KEEPER_START: Duration = Duration::from_secs(30);

/// How long a connection must have held to be made again once it breaks.
///
/// Needed because one that breaks over the same message each time would be made
/// again without end.
const SHORTEST_LINK: Duration = Duration::from_secs(1);

/// What a window that lost its keeper tells its programs.
const KEEPER_GONE: &str = "Storvald's keeper of programs ended";

/// What waits for one answer of the keeper.
type Waiter<T> = Mutex<HashMap<String, Sender<T>>>;

/// A hearer, locked while it hears.
///
/// Needed apart from the list of them: a terminal that closes takes its own
/// out of the list while the link's thread hands it what was written, and
/// would wait for that thread else.
type Shared<T> = Arc<Mutex<T>>;

/// A program with lines, as the window hears it.
struct Piped {
    hear: HearProgram,
    /// The lines before this number an earlier window took in. `u64::MAX`
    /// until the keeper said (`FromKeeper::Attached`).
    heard_before: u64,
}

/// The window's talk with one keeper, over one connection after the other.
struct Link {
    /// The data folder, whose `keeper.json` says where the keeper listens.
    data: PathBuf,
    /// Held while the connection is made again: what is said then waits.
    to_keeper: Mutex<Arc<TcpStream>>,
    keeper_pid: u32,
    consoles: Mutex<HashMap<String, Shared<HearConsole>>>,
    piped: Mutex<HashMap<String, Shared<Piped>>>,
    /// How much of each program was heard: the number of its next line, or of
    /// its next byte on a console.
    heard: Mutex<HashMap<String, u64>>,
    starts: Waiter<Result<Option<u32>, String>>,
    attaches: Waiter<Option<(Option<u32>, ConsoleSize, Value)>>,
    lists: Mutex<Vec<Sender<Vec<KeptRun>>>>,
    /// The window left: nothing more is sent, and no line is heard.
    has_left: AtomicBool,
    /// The keeper is gone, or hears this window no more. Nothing more is sent:
    /// a program that is let go of now runs on, for the next start to find.
    is_lost: AtomicBool,
    /// Held while a line is handed on, and while the window leaves: every
    /// line it heard is counted by then.
    handing: Mutex<()>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Link {
    fn console(&self, key: &str) -> Option<Shared<HearConsole>> {
        locked(&self.consoles).get(key).cloned()
    }

    fn piped(&self, key: &str) -> Option<Shared<Piped>> {
        locked(&self.piped).get(key).cloned()
    }

    /// Has `hear` hear the console `key` from now on.
    fn hear_console(&self, key: &str, hear: HearConsole) {
        locked(&self.heard).remove(key);
        locked(&self.consoles).insert(key.to_string(), Arc::new(Mutex::new(hear)));
    }

    /// Has `hear` hear the program with lines `key` from now on.
    /// `heard_before`: see `Piped`.
    fn hear_piped(&self, key: &str, hear: HearProgram, heard_before: u64) {
        locked(&self.heard).remove(key);
        locked(&self.piped).insert(key.to_string(), Arc::new(Mutex::new(Piped { hear, heard_before })));
    }

    /// Tells the program `key` of its end, and forgets it.
    fn tell_end(&self, key: &str, why: &str) {
        let console: Option<Shared<HearConsole>> = locked(&self.consoles).remove(key);
        if let Some(hear) = console {
            (locked(&hear))(FromConsole::Ended(why.to_string()));
        }
        let piped: Option<Shared<Piped>> = locked(&self.piped).remove(key);
        if let Some(piped) = piped {
            (locked(&piped).hear)(FromProgram::Ended(why.to_string()));
        }
    }

    /// Connects to the keeper `keeper.json` in `data` names, and says the token.
    ///
    /// Returns the connection and the keeper's process id, or why there is none:
    /// no keeper runs, or it does not answer.
    fn greet(data: &Path) -> Result<(Arc<TcpStream>, u32), String> {
        let bytes: Vec<u8> = std::fs::read(data.join(FILE_NAME)).map_err(|e| e.to_string())?;
        let file: KeeperFile = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if file.protocol != PROTOCOL {
            return Err(format!("a keeper of another version ({})", file.protocol));
        }
        let address: SocketAddr = (Ipv4Addr::LOCALHOST, file.port).into();
        let mut stream: TcpStream = TcpStream::connect_timeout(&address, Duration::from_secs(1)).map_err(|e| e.to_string())?;
        let _ = stream.set_nodelay(true);
        write_frame(&mut stream, &ToKeeper::Hello { token: file.token, protocol: PROTOCOL }, &[]).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(LONGEST_ANSWER)).map_err(|e| e.to_string())?;
        let keeper_pid: u32 = match read_frame::<FromKeeper>(&mut stream).map_err(|e| e.to_string())? {
            (FromKeeper::Welcome { pid, .. }, _) => pid,
            (other, _) => return Err(format!("the keeper said {other:?}")),
        };
        stream.set_read_timeout(None).map_err(|e| e.to_string())?;
        Ok((Arc::new(stream), keeper_pid))
    }

    /// Connects to the keeper `keeper.json` in `data` names.
    ///
    /// Returns why not: there is none, or it does not answer.
    fn connect(data: &Path) -> Result<Arc<Link>, String> {
        let (stream, keeper_pid): (Arc<TcpStream>, u32) = Link::greet(data)?;
        let link: Arc<Link> = Arc::new(Link { data: data.to_path_buf(), to_keeper: Mutex::new(stream.clone()), keeper_pid, consoles: Mutex::default(), piped: Mutex::default(), heard: Mutex::default(), starts: Mutex::default(), attaches: Mutex::default(), lists: Mutex::default(), has_left: AtomicBool::new(false), is_lost: AtomicBool::new(false), handing: Mutex::new(()) });
        let hearing: Arc<Link> = link.clone();
        std::thread::Builder::new().name("storvald-keeper-link".to_string()).spawn(move || hearing.hear(stream)).map_err(|e| e.to_string())?;
        Ok(link)
    }

    /// Sends `ask` to the keeper, unless the window left or the keeper is lost.
    fn send(&self, ask: &ToKeeper, body: &[u8]) {
        if self.has_left.load(Ordering::Acquire) || self.is_lost.load(Ordering::Acquire) {
            return;
        }
        let stream = locked(&self.to_keeper);
        if write_frame(&mut &**stream, ask, body).is_err() {
            // `hear` notices, and connects again.
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Hears the keeper on `stream`, and on the connections that come after it,
    /// until the keeper is gone. Then each program is told of its end.
    fn hear(&self, mut stream: Arc<TcpStream>) {
        loop {
            let began: Instant = Instant::now();
            let is_replaced: bool = self.hear_until_it_breaks(&stream);
            // The keeper may still hear this window: it is to know that nobody
            // listens.
            let _ = stream.shutdown(Shutdown::Both);
            // A window that leaves holds `handing` until it said so (`leave`).
            drop(locked(&self.handing));
            if self.has_left.load(Ordering::Acquire) {
                return;
            }
            let may_connect: bool = !is_replaced && began.elapsed() > SHORTEST_LINK;
            match may_connect.then(|| self.connect_again()).flatten() {
                Some(again) => stream = again,
                None => break,
            }
        }
        self.is_lost.store(true, Ordering::Release);
        let keys: Vec<String> = locked(&self.consoles).keys().chain(locked(&self.piped).keys()).cloned().collect();
        for key in keys {
            self.tell_end(&key, KEEPER_GONE);
        }
    }

    /// Returns whether another window took this one's place.
    fn hear_until_it_breaks(&self, mut from: &TcpStream) -> bool {
        while let Ok((says, body)) = read_frame::<FromKeeper>(&mut from) {
            if says == FromKeeper::Replaced {
                return true;
            }
            self.take(says, body);
        }
        false
    }

    /// Connects to the same keeper once more, and has it send what each program
    /// said since this window stopped hearing it.
    ///
    /// Needed because the programs run on in the keeper: without this a chat says
    /// that Claude ended, while that Claude goes on changing files.
    ///
    /// Gotcha: what was said to a program while the connection broke can be lost.
    ///
    /// Returns the connection; `None` when that keeper is gone, and its programs
    /// with it.
    fn connect_again(&self) -> Option<Arc<TcpStream>> {
        let mut to_keeper = locked(&self.to_keeper);
        let (stream, _): (Arc<TcpStream>, u32) = Link::greet(&self.data).ok().filter(|(_, pid)| *pid == self.keeper_pid)?;
        let keys: Vec<String> = locked(&self.consoles).keys().chain(locked(&self.piped).keys()).cloned().collect();
        for key in keys {
            let heard: u64 = locked(&self.heard).get(&key).copied().unwrap_or_default();
            write_frame(&mut &*stream, &ToKeeper::Attach { key, heard: Some(heard) }, &[]).ok()?;
        }
        *to_keeper = stream.clone();
        Some(stream)
    }

    /// Takes in one thing the keeper said.
    fn take(&self, says: FromKeeper, body: Vec<u8>) {
        match says {
            // `Replaced` ends the talk (`hear_until_it_breaks`).
            FromKeeper::Welcome { .. } | FromKeeper::Replaced => {}
            FromKeeper::Started { key, pid } => {
                if let Some(waiter) = locked(&self.starts).remove(&key) {
                    let _ = waiter.send(Ok(pid));
                }
            }
            FromKeeper::NotStarted { key, why } => {
                // A console's start hears why from its waiter alone.
                locked(&self.consoles).remove(&key);
                let waiter: Option<Sender<Result<Option<u32>, String>>> = locked(&self.starts).remove(&key);
                match waiter {
                    Some(waiter) => drop(waiter.send(Err(why))),
                    None => self.tell_end(&key, &why),
                }
            }
            FromKeeper::Wrote { key } => {
                *locked(&self.heard).entry(key.clone()).or_default() += body.len() as u64;
                if let Some(hear) = self.console(&key) {
                    (locked(&hear))(FromConsole::Wrote(body));
                }
            }
            FromKeeper::Ended { key, why } => self.tell_end(&key, &why),
            FromKeeper::Line { key, index, line } => self.hand_on(&key, index, line),
            FromKeeper::Attached { key, pid, columns, lines, heard, note } => {
                if let Some(piped) = self.piped(&key) {
                    locked(&piped).heard_before = heard;
                }
                // More already, when the keeper did not hear what was taken in
                // last.
                locked(&self.heard).entry(key.clone()).and_modify(|known| *known = heard.max(*known)).or_insert(heard);
                if let Some(waiter) = locked(&self.attaches).remove(&key) {
                    let _ = waiter.send(Some((pid, ConsoleSize { columns, lines }, note)));
                }
            }
            FromKeeper::CaughtUp { key } => {
                if let Some(piped) = self.piped(&key) {
                    (locked(&piped).hear)(FromProgram::CaughtUp);
                }
            }
            FromKeeper::NotKept { key } => {
                let waiter = locked(&self.attaches).remove(&key);
                match waiter {
                    Some(waiter) => {
                        locked(&self.consoles).remove(&key);
                        locked(&self.piped).remove(&key);
                        let _ = waiter.send(None);
                    }
                    // Asked by `connect_again`: it ended while the connection was
                    // broken.
                    None => self.tell_end(&key, ""),
                }
            }
            FromKeeper::Kept { programs } => {
                for waiter in std::mem::take(&mut *locked(&self.lists)) {
                    let _ = waiter.send(programs.clone());
                }
            }
        }
    }

    /// Hands the line with the number `index` of the program `key` to its
    /// hearer, and tells the keeper it was taken in.
    fn hand_on(&self, key: &str, index: u64, line: String) {
        let _handing = locked(&self.handing);
        if self.has_left.load(Ordering::Acquire) {
            return;
        }
        let Some(piped) = self.piped(key) else { return };
        locked(&self.heard).insert(key.to_string(), index + 1);
        let mut piped = locked(&piped);
        if index < piped.heard_before {
            (piped.hear)(FromProgram::Again(line));
        } else {
            (piped.hear)(FromProgram::Line(line));
            self.send(&ToKeeper::Heard { key: key.to_string(), through: index + 1 }, &[]);
        }
    }

    /// Asks the keeper and waits for its answer, `LONGEST_ANSWER` at most.
    fn ask<T>(&self, waiters: &Waiter<T>, key: &str, ask: &ToKeeper) -> Option<T> {
        let (waiter, answer): (Sender<T>, Receiver<T>) = mpsc::channel();
        locked(waiters).insert(key.to_string(), waiter);
        self.send(ask, &[]);
        answer.recv_timeout(LONGEST_ANSWER).ok()
    }

    /// Forwards what is said to the program `key` on `lines`, and ends it once
    /// they end: when its chat lets go of it, not when the window leaves.
    fn forward(self: &Arc<Link>, key: String, lines: Receiver<String>) {
        let link: Arc<Link> = self.clone();
        // An error: the OS has no thread to give, and nothing said reaches it.
        let _ = std::thread::Builder::new().name("storvald-to-keeper".to_string()).spawn(move || {
            for line in lines {
                link.send(&ToKeeper::Say { key: key.clone(), line }, &[]);
            }
            link.send(&ToKeeper::Close { key }, &[]);
        });
    }
}

/// A console in the keeper.
struct KeptConsole {
    key: String,
    pid: u32,
    link: Arc<Link>,
}

impl Console for KeptConsole {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn write(&self, bytes: Vec<u8>) {
        self.link.send(&ToKeeper::Write { key: self.key.clone() }, &bytes);
    }

    fn resize(&self, size: ConsoleSize) {
        self.link.send(&ToKeeper::Resize { key: self.key.clone(), columns: size.columns, lines: size.lines }, &[]);
    }

    fn shows_itself_again(&self) -> bool {
        cfg!(windows)
    }
}

impl Drop for KeptConsole {
    /// Ends the program, unless the window left: then the next one goes on
    /// with it.
    fn drop(&mut self) {
        locked(&self.link.consoles).remove(&self.key);
        self.link.send(&ToKeeper::Close { key: self.key.clone() }, &[]);
    }
}

/// How a window finds its keeper when there is none yet.
pub enum KeeperStart {
    /// Starts this program as `storvald keeper <data folder>`.
    ThisProgram,
    /// Starts none: a test runs one (`keeper::run`) itself.
    None,
}

/// The programs of a window whose terminals and chats run in a keeper.
pub struct KeptPrograms {
    os: Arc<OsPrograms>,
    data: PathBuf,
    starts_keeper: KeeperStart,
    link: Mutex<Option<Arc<Link>>>,
    /// Held by the one that connects or starts a keeper: the others wait for
    /// that one.
    ///
    /// Needed apart from `link`, which the window's own thread asks for: it
    /// would wait for a keeper that starts.
    connecting: Mutex<()>,
}

impl KeptPrograms {
    /// For the window whose data is in `data`.
    pub fn new(data: &Path, starts_keeper: KeeperStart) -> KeptPrograms {
        KeptPrograms { os: Arc::new(OsPrograms::default()), data: data.to_path_buf(), starts_keeper, link: Mutex::new(None), connecting: Mutex::new(()) }
    }

    /// The connection with the keeper: the one there is, else a new one to
    /// the keeper there is, else to a new keeper when `may_start`.
    ///
    /// Returns why there is none.
    fn link(&self, may_start: bool) -> Result<Arc<Link>, String> {
        let _connecting = locked(&self.connecting);
        let kept: Option<Arc<Link>> = locked(&self.link).clone();
        if let Some(kept) = kept.filter(|kept| !kept.is_lost.load(Ordering::Acquire)) {
            return Ok(kept);
        }
        let connected: Arc<Link> = match Link::connect(&self.data) {
            Ok(connected) => connected,
            Err(_) if may_start => self.start_keeper()?,
            Err(why) => return Err(why),
        };
        self.os.count_in_storvald(connected.keeper_pid);
        *locked(&self.link) = Some(connected.clone());
        Ok(connected)
    }

    /// Starts a keeper and connects to it.
    fn start_keeper(&self) -> Result<Arc<Link>, String> {
        let mut keeper: Option<std::process::Child> = None;
        if let KeeperStart::ThisProgram = self.starts_keeper {
            let program: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
            let command = |is_on_its_own: bool| {
                let mut command: std::process::Command = std::process::Command::new(&program);
                command.arg(KEEPER).arg(&self.data).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                on_its_own(&mut command, is_on_its_own);
                command
            };
            // A job that lets no program out refuses the first: the keeper then
            // ends with it, as the window's programs did before.
            keeper = Some(command(true).spawn().or_else(|_| command(false).spawn()).map_err(|e| format!("{}: {e}", program.display()))?);
        }
        let began: Instant = Instant::now();
        loop {
            // Looked at before the file is: one that ended wrote none after.
            let has_ended: bool = keeper.as_mut().is_some_and(|keeper| !matches!(keeper.try_wait(), Ok(None)));
            match Link::connect(&self.data) {
                Ok(link) => return Ok(link),
                Err(why) if has_ended || began.elapsed() > LONGEST_KEEPER_START => return Err(format!("Storvald's keeper of programs did not start: {why}")),
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }
}

/// Has the keeper's process stand on its own: no console window, and, when
/// `leaves_the_job`, out of a job the window is in, which would end it with
/// the window.
#[cfg(windows)]
fn on_its_own(command: &mut std::process::Command, leaves_the_job: bool) {
    use std::os::windows::process::CommandExt;
    /// Windows' own names and numbers for them.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | if leaves_the_job { CREATE_BREAKAWAY_FROM_JOB } else { 0 });
}

#[cfg(not(windows))]
fn on_its_own(command: &mut std::process::Command, _leaves_the_job: bool) {
    use std::os::unix::process::CommandExt;
    // Its own group: a terminal's Ctrl+C to the window does not reach it.
    command.process_group(0);
}

impl Programs for KeptPrograms {
    fn claude(&self) -> Option<PathBuf> {
        self.os.claude()
    }

    fn rinko(&self, places: RinkoPlaces<'_>) -> Option<PathBuf> {
        self.os.rinko(places)
    }

    fn has(&self, needed: Needed) -> bool {
        self.os.has(needed)
    }

    fn follow_path_of_pc(&self) {
        self.os.follow_path_of_pc();
    }

    fn make_repository(&self, folder: &Path) -> Result<(), String> {
        self.os.make_repository(folder)
    }

    fn fetch_folder(&self, repository: &str, folder: &str, into: &Path) -> Result<(), String> {
        self.os.fetch_folder(repository, folder, into)
    }

    fn sessions(&self) -> Result<Vec<LiveSession>, String> {
        self.os.sessions()
    }

    fn get_ready(&self) -> Result<(), String> {
        self.link(true).map(drop)
    }

    fn start_on_console(&self, key: &str, start: &ProgramStart, size: ConsoleSize, hear: HearConsole) -> Result<Box<dyn Console>, String> {
        let link: Arc<Link> = self.link(true)?;
        link.hear_console(key, hear);
        let ask: ToKeeper = ToKeeper::StartConsole { key: key.to_string(), start: start.clone(), columns: size.columns, lines: size.lines };
        let pid: u32 = match link.ask(&link.starts, key, &ask) {
            Some(Ok(Some(pid))) => pid,
            Some(Err(why)) => return Err(format!("{}: {why}", start.program.display())),
            _ => return Err(format!("{}: Storvald's keeper of programs did not answer", start.program.display())),
        };
        Ok(Box::new(KeptConsole { key: key.to_string(), pid, link }))
    }

    fn programs_over(&self, pid: u32) -> Vec<u32> {
        self.os.programs_over(pid)
    }

    fn has_started_any(&self, pid: u32) -> bool {
        self.os.has_started_any(pid)
    }

    fn show_window(&self, pid: u32, folder: &Path) -> bool {
        self.os.show_window(pid, folder)
    }

    fn start_piped(&self, key: &str, start: ProgramStart, mut hear: HearProgram) -> Sender<String> {
        let (to_program, lines): (Sender<String>, Receiver<String>) = mpsc::channel();
        match self.link(true) {
            Ok(link) => {
                link.hear_piped(key, hear, 0);
                link.send(&ToKeeper::StartPiped { key: key.to_string(), start }, &[]);
                link.forward(key.to_string(), lines);
            }
            // On a thread, as all it hears: the one who calls may hold what
            // the hearer waits for.
            // An error: the OS has no thread to give, and the chat shows that
            // it runs until the person closes it.
            Err(why) => drop(std::thread::Builder::new().name("storvald-no-keeper".to_string()).spawn(move || hear(FromProgram::Ended(why)))),
        }
        to_program
    }

    fn has_bin(&self, place: &Path) -> bool {
        self.os.has_bin(place)
    }

    fn put_in_bin(&self, place: &Path) -> Result<(), String> {
        self.os.put_in_bin(place)
    }

    fn delete_for_good(&self, place: &Path) -> Result<(), String> {
        self.os.delete_for_good(place)
    }

    fn show_in_folder(&self, place: &Path) -> Result<(), String> {
        self.os.show_in_folder(place)
    }

    fn outlive_a_restart(&self) -> bool {
        true
    }

    fn kept(&self) -> Vec<KeptRun> {
        let Ok(link) = self.link(false) else { return Vec::new() };
        let (waiter, answer): (Sender<Vec<KeptRun>>, Receiver<Vec<KeptRun>>) = mpsc::channel();
        locked(&link.lists).push(waiter);
        link.send(&ToKeeper::List, &[]);
        answer.recv_timeout(LONGEST_ANSWER).unwrap_or_default()
    }

    fn attach_console(&self, key: &str, hear: HearConsole) -> Option<(Box<dyn Console>, ConsoleSize)> {
        let link: Arc<Link> = self.link(false).ok()?;
        link.hear_console(key, hear);
        let (pid, size, _) = link.ask(&link.attaches, key, &ToKeeper::Attach { key: key.to_string(), heard: None }).flatten()?;
        Some((Box::new(KeptConsole { key: key.to_string(), pid: pid.unwrap_or_default(), link }), size))
    }

    fn attach_piped(&self, key: &str, hear: HearProgram) -> Option<(Sender<String>, Value)> {
        let link: Arc<Link> = self.link(false).ok()?;
        link.hear_piped(key, hear, u64::MAX);
        let (_, _, note) = link.ask(&link.attaches, key, &ToKeeper::Attach { key: key.to_string(), heard: None }).flatten()?;
        let (to_program, lines): (Sender<String>, Receiver<String>) = mpsc::channel();
        link.forward(key.to_string(), lines);
        Some((to_program, note))
    }

    fn keep_note(&self, key: &str, note: Value) {
        if let Some(link) = locked(&self.link).as_ref() {
            link.send(&ToKeeper::Note { key: key.to_string(), note }, &[]);
        }
    }

    fn turn_over(&self, key: &str) {
        if let Some(link) = locked(&self.link).as_ref() {
            let before: u64 = locked(&link.heard).get(key).copied().unwrap_or_default();
            link.send(&ToKeeper::Trim { key: key.to_string(), before }, &[]);
        }
    }

    fn leave(&self, ends_all: bool) {
        let Some(link) = locked(&self.link).clone() else { return };
        let _handing = locked(&link.handing);
        link.send(&ToKeeper::Goodbye { ends_all }, &[]);
        link.has_left.store(true, Ordering::Release);
    }
}
