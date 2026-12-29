//! The guest's process and its connection, on threads of their own: what the
//! guest says waits here (`News`) for the next frame of this program.

use std::io::BufReader;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use gogo_ui::{MouseCursor, Px, RectPx};

use super::guest::{AnotherVersion, GuestPlace};
use super::message::{Drawn, FromGuest, PictureId, Reader, ToGuest, VERSION, read_message, write_message};
use super::pictures::{OuterPictures, Way};
use super::process::Process;
use crate::Waker;

/// How often a program that has not connected yet is looked for: in the first
/// second, in which most connect, and after it.
const LOOK_FOR_PROGRAM_EVERY: [Duration; 2] = [Duration::from_millis(2), Duration::from_millis(20)];

/// The longest a program that connects may take to say who it is, on a PC with
/// much else to do.
const LONGEST_HELLO: Duration = Duration::from_secs(3);

/// How long a guest has to save what its user made and end, once it was told
/// to: then it is killed. A little longer than the three seconds after which it
/// ends itself.
const LONGEST_GOODBYE: Duration = Duration::from_millis(3500);

/// How long the guest's process may take to end after its connection closed,
/// and after that of the last program it started.
///
/// Short, because a command that starts its program again would do so
/// meanwhile, and that one would open a window.
const LONGEST_END: Duration = Duration::from_millis(200);

/// What `Guest` and the guest's threads share.
pub(super) struct Link {
    news: Mutex<News>,
    /// Told when `News::next` is set, and when a program is gone.
    pub(super) picture_came: Condvar,
    pub(super) process: Mutex<Process>,
    /// The connection of the program that is inside now.
    connection: Mutex<Option<Arc<TcpStream>>>,
    /// `Guest` is gone: the threads end.
    is_dropped: AtomicBool,
    /// The program that `end` told of it has saved, or is gone.
    has_saved: AtomicBool,
    /// `end` is through: nothing of the guest runs any more.
    is_over: AtomicBool,
    wake: Waker,
}

/// What the guest said, for the next `Guest::update`.
pub(super) struct News {
    pub(super) place: GuestPlace,
    /// Where to send messages for a program that has just connected, and has
    /// heard nothing yet.
    pub(super) new_program: Option<Sender<ToGuest>>,
    pub(super) process_id: Option<u32>,
    /// The last program that connected was built with a TurboDot that says other
    /// things (`VERSION`), and was sent away: an older one, or a newer one.
    pub(super) another_version: Option<AnotherVersion>,
    pub(super) way: Way,
    /// The set the program draws into.
    pub(super) pictures: Option<Arc<OuterPictures>>,
    /// The newest picture that is not shown yet.
    pub(super) next: Option<Next>,
    /// Nothing moves in the program since it heard so many counted messages.
    /// `None`: something does.
    pub(super) at_rest_since: Option<u64>,
    pub(super) cursor: MouseCursor,
    pub(super) caret: Option<RectPx>,
    pub(super) holds_mouse: bool,
    /// The program's pages follow their `.gogo` files, as it said last.
    pub(super) is_following_page_files: bool,
}

/// A picture that can be shown.
pub(super) struct Next {
    pub(super) pictures: Arc<OuterPictures>,
    pub(super) drawn: Drawn,
    pub(super) came_at: Instant,
}

impl News {
    /// There is no program inside any more. Its last picture stays.
    fn program_is_gone(&mut self, place: GuestPlace) {
        self.place = place;
        self.new_program = None;
        self.at_rest_since = None;
        self.cursor = MouseCursor::Arrow;
        self.caret = None;
        self.holds_mouse = false;
        self.is_following_page_files = false;
    }

    /// A program is inside that has drawn nothing yet: it gets pictures of its
    /// own.
    fn program_is_here(&mut self, process_id: u32, to_program: Sender<ToGuest>) {
        self.place = GuestPlace::Inside;
        self.new_program = Some(to_program);
        self.process_id = Some(process_id);
        self.another_version = None;
        self.pictures = None;
        self.next = None;
    }
}

impl Link {
    /// Hears the programs `process` starts, which connect to `listener` and say
    /// `word`, until the process has ended.
    ///
    /// Returns why there is no thread for that.
    pub(super) fn start(process: Process, listener: TcpListener, word: String, wake: Waker) -> Result<Arc<Link>, String> {
        let news: News = News { place: GuestPlace::Starting, new_program: None, process_id: None, another_version: None, way: Way::Textures, pictures: None, next: None, at_rest_since: None, cursor: MouseCursor::Arrow, caret: None, holds_mouse: false, is_following_page_files: false };
        let link: Arc<Link> = Arc::new(Link { news: Mutex::new(news), picture_came: Condvar::new(), process: Mutex::new(process), connection: Mutex::new(None), is_dropped: AtomicBool::new(false), has_saved: AtomicBool::new(false), is_over: AtomicBool::new(false), wake });
        let of_thread: Arc<Link> = link.clone();
        std::thread::Builder::new().name("turbodot-guest".to_string()).spawn(move || of_thread.run(listener, &word)).map_err(|why| format!("no thread for the program: {why}"))?;
        Ok(link)
    }

    pub(super) fn news(&self) -> MutexGuard<'_, News> {
        self.news.lock().unwrap()
    }

    /// Has the program inside end as `end` does. The guest goes on, and another
    /// program of it can come inside.
    ///
    /// Returns whether one was there to hear it.
    pub(super) fn end_program(&self) -> bool {
        self.connection.lock().unwrap().as_ref().is_some_and(|connection| connection.shutdown(Shutdown::Write).is_ok())
    }

    /// See `GuestEnd::has_saved`.
    pub(super) fn has_saved(&self) -> bool {
        self.has_saved.load(Ordering::Relaxed)
    }

    /// See `GuestEnd::is_over`.
    pub(super) fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }

    /// Ends the guest: the program inside hears the end of the connection as the
    /// end of this program, and has its time to save. Then its process is
    /// killed, if it goes on.
    pub(super) fn end(self: &Arc<Link>) {
        self.is_dropped.store(true, Ordering::Relaxed);
        let is_told: bool = self.end_program();
        if !is_told {
            self.process.lock().unwrap().kill();
        }
        let link: Arc<Link> = self.clone();
        let end = move || {
            let start: Instant = Instant::now();
            while is_told && link.connection.lock().unwrap().is_some() && start.elapsed() < LONGEST_GOODBYE {
                std::thread::sleep(Duration::from_millis(5));
            }
            // Also one of an older TurboDot, which doesn't say `Saved`.
            link.note_end(&link.has_saved);
            if !is_told || link.exit_code_within(LONGEST_END).is_none() {
                let mut process = link.process.lock().unwrap();
                process.kill();
                process.wait();
            }
            link.note_end(&link.is_over);
        };
        // With no thread to be had, the program inside still ends by itself.
        if std::thread::Builder::new().name("turbodot-guest-end".to_string()).spawn(end).is_err() {
            self.note_end(&self.has_saved);
            self.note_end(&self.is_over);
        }
    }

    /// `flag`: how far the end is now.
    fn note_end(&self, flag: &AtomicBool) {
        flag.store(true, Ordering::Relaxed);
        self.wake.wake();
    }

    /// Waits until the process has ended, `longest` at most.
    ///
    /// Returns its exit code, `Some(None)` when it has none.
    fn exit_code_within(&self, longest: Duration) -> Option<Option<i32>> {
        let start: Instant = Instant::now();
        loop {
            let code: Option<Option<i32>> = self.process.lock().unwrap().exit_code();
            if code.is_some() || start.elapsed() > longest {
                return code;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // ---- On the guest's thread ----------------------------------------------

    fn run(&self, listener: TcpListener, word: &str) {
        let mut listener: Option<TcpListener> = Some(listener);
        while let Some((from_program, process_id)) = listener.as_ref().and_then(|listener| self.wait_for_program(listener, word)) {
            let is_the_process: bool = self.process.lock().unwrap().child_mut().id() == process_id;
            if is_the_process {
                // No other program is to come.
                listener = None;
            }
            self.talk(from_program, process_id);
            if !is_the_process {
                self.say_gone(GuestPlace::Waiting);
            }
        }
        let exit_code: Option<i32> = self.exit_code_within(LONGEST_GOODBYE).flatten();
        self.say_gone(GuestPlace::Ended { exit_code });
    }

    fn say_gone(&self, place: GuestPlace) {
        self.news().program_is_gone(place);
        self.picture_came.notify_all();
        self.wake.wake();
    }

    /// Waits until a program connects and says the word.
    ///
    /// Returns its connection and its process id; `None` when the guest's
    /// process ended first, or `Guest` is gone.
    fn wait_for_program(&self, listener: &TcpListener, word: &str) -> Option<(BufReader<Reader>, u32)> {
        listener.set_nonblocking(true).ok()?;
        let start: Instant = Instant::now();
        while !self.is_dropped.load(Ordering::Relaxed) {
            if let Ok((stream, _)) = listener.accept() {
                match greet(stream, word) {
                    Greeted::Program(from_program, process_id) => return Some((from_program, process_id)),
                    Greeted::OfAnotherVersion(version) => {
                        log::warn!("TURBODOT_INSIDE the program was built with another version of TurboDot: it is one of its own");
                        self.news().another_version = Some(version);
                        self.wake.wake();
                    }
                    Greeted::Stranger => log::warn!("TURBODOT_INSIDE a program connected that is not the one started here"),
                }
            } else if self.process.lock().unwrap().exit_code().is_some() {
                return None;
            }
            let [soon, later]: [Duration; 2] = LOOK_FOR_PROGRAM_EVERY;
            std::thread::sleep(if start.elapsed() < Duration::from_secs(1) { soon } else { later });
        }
        None
    }

    /// Hears a program until it closes the connection.
    ///
    /// A second thread writes to it, so that a program that reads nothing holds
    /// up nobody.
    fn talk(&self, mut from_program: BufReader<Reader>, process_id: u32) {
        let connection: Arc<TcpStream> = from_program.get_ref().0.clone();
        let writer: Arc<TcpStream> = connection.clone();
        let (to_program, messages): (Sender<ToGuest>, Receiver<ToGuest>) = mpsc::channel();
        if std::thread::Builder::new().name("turbodot-to-guest".to_string()).spawn(move || write_all(&writer, messages)).is_err() {
            return;
        }
        *self.connection.lock().unwrap() = Some(connection);
        self.process.lock().unwrap().set_ends_with_us(false);
        self.news().program_is_here(process_id, to_program.clone());
        self.wake.wake();
        let mut line: Vec<u8> = Vec::new();
        while let Some(message) = read_message(&mut from_program, &mut line) {
            match message {
                FromGuest::Saved => self.note_end(&self.has_saved),
                message if !self.is_dropped.load(Ordering::Relaxed) => self.hear(message, &to_program),
                _ => {}
            }
        }
        self.process.lock().unwrap().set_ends_with_us(true);
        *self.connection.lock().unwrap() = None;
    }

    fn hear(&self, message: FromGuest, to_program: &Sender<ToGuest>) {
        match message {
            FromGuest::Hello { .. } | FromGuest::Saved => return,
            FromGuest::Drawn(drawn) => return self.picture_drawn(drawn, to_program),
            FromGuest::CannotOpen { set, why } => {
                let mut news: MutexGuard<'_, News> = self.news();
                if news.pictures.as_ref().is_none_or(|pictures| pictures.set != set) {
                    return;
                }
                log::info!("TURBODOT_INSIDE the program inside cannot use this program's textures, its pictures go through memory: {why}");
                news.way = Way::Memory;
                news.pictures = None;
            }
            FromGuest::AtRest { heard } => self.news().at_rest_since = Some(heard),
            FromGuest::Cursor(cursor) => self.news().cursor = cursor,
            FromGuest::Caret(caret) => self.news().caret = caret.map(|[left, top, width, height]| RectPx { x: Px(left), y: Px(top), w: Px(width), h: Px(height) }),
            FromGuest::HoldsMouse(holds_mouse) => self.news().holds_mouse = holds_mouse,
            FromGuest::FollowsPageFiles(is_following) => self.news().is_following_page_files = is_following,
            FromGuest::InOwnWindow(is_in_own_window) => self.news().place = if is_in_own_window { GuestPlace::InOwnWindow } else { GuestPlace::Inside },
        }
        self.wake.wake();
    }

    /// Makes `drawn` the next picture once it can be shown.
    fn picture_drawn(&self, drawn: Drawn, to_program: &Sender<ToGuest>) {
        let of_set = |pictures: &Arc<OuterPictures>| pictures.set == drawn.set;
        // A picture of a set that was replaced since is not waited for.
        let Some(pictures) = self.news().pictures.clone().filter(of_set) else { return };
        let free = |picture: PictureId| _ = to_program.send(ToGuest::Free { set: drawn.set, picture, after: 0 });
        let is_there: bool = pictures.wait_until_drawn(&drawn);
        if !is_there || drawn.picture == PictureId::Memory {
            free(drawn.picture);
        }
        if !is_there {
            log::warn!("TURBODOT_INSIDE a picture never came");
            // It is not shown, and the program waits for that no longer.
            let _ = to_program.send(ToGuest::Seen);
            return;
        }
        let passed_by: Option<Next> = {
            let mut news: MutexGuard<'_, News> = self.news();
            news.at_rest_since = None;
            news.next.replace(Next { pictures: pictures.clone(), drawn: drawn.clone(), came_at: Instant::now() })
        };
        if let Some(passed_by) = passed_by.filter(|next| next.pictures.set == pictures.set && next.drawn.picture != PictureId::Memory) {
            free(passed_by.drawn.picture);
        }
        self.picture_came.notify_all();
        self.wake.wake();
    }
}

/// Who connected.
enum Greeted {
    /// The program that was started here: its connection and its process id.
    Program(BufReader<Reader>, u32),
    /// The same, but what it says is not understood here.
    OfAnotherVersion(AnotherVersion),
    Stranger,
}

/// Hears a program's first message.
fn greet(stream: TcpStream, word: &str) -> Greeted {
    let hello = || {
        // Windows hands on that the listener does not wait.
        stream.set_nonblocking(false).ok()?;
        stream.set_nodelay(true).ok()?;
        stream.set_read_timeout(Some(LONGEST_HELLO)).ok()?;
        let mut from: BufReader<Reader> = BufReader::new(Reader(Arc::new(stream)));
        let FromGuest::Hello { word, version, process_id } = read_message(&mut from, &mut Vec::new())? else { return None };
        Some((from, word, version, process_id))
    };
    let Some((from, said, version, process_id)) = hello() else { return Greeted::Stranger };
    let mut connection: &TcpStream = &from.get_ref().0;
    if said != word || version != VERSION {
        let _ = write_message(&mut connection, &ToGuest::NotYou);
        // Each TurboDot that says other things has a higher number.
        let version: AnotherVersion = if version < VERSION { AnotherVersion::Older } else { AnotherVersion::Newer };
        return if said == word { Greeted::OfAnotherVersion(version) } else { Greeted::Stranger };
    }
    match connection.set_read_timeout(None) {
        Ok(()) => Greeted::Program(from, process_id),
        Err(_) => Greeted::Stranger,
    }
}

/// Writes what is sent to a program, until it or all who send are gone.
fn write_all(mut to: &TcpStream, messages: Receiver<ToGuest>) {
    let mut is_open: bool = write_message(&mut to, &ToGuest::Welcome).is_ok();
    while is_open {
        let Ok(message) = messages.recv() else { return };
        is_open = write_message(&mut to, &message).is_ok();
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    /// A program built with another TurboDot is told from a stranger: it knows
    /// the word. Both are sent away.
    #[test]
    fn a_program_of_another_version_is_no_stranger() {
        let greeted = |word: &str, version: u32| {
            let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let mut program: TcpStream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            write_message(&mut program, &FromGuest::Hello { word: word.to_string(), version, process_id: 7 }).unwrap();
            let greeted: Greeted = greet(listener.accept().unwrap().0, "the word");
            let answer: Option<ToGuest> = if let Greeted::Program(..) = greeted { None } else { read_message(&mut BufReader::new(program), &mut Vec::new()) };
            (greeted, answer)
        };
        assert!(matches!(greeted("the word", VERSION), (Greeted::Program(_, 7), None)));
        assert!(matches!(greeted("the word", VERSION + 1), (Greeted::OfAnotherVersion(AnotherVersion::Newer), Some(ToGuest::NotYou))));
        assert!(matches!(greeted("the word", VERSION - 1), (Greeted::OfAnotherVersion(AnotherVersion::Older), Some(ToGuest::NotYou))));
        assert!(matches!(greeted("a word", VERSION + 1), (Greeted::Stranger, Some(ToGuest::NotYou))));
    }
}
