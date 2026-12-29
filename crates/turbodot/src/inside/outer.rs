//! `Outer`: the program this one runs inside, as the loop (`Loop`) has it in
//! place of a window.

use std::io::{self, BufRead, BufReader, ErrorKind};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use gogo_ui::{MouseCursor, WholeSizePx};

use super::message::{Drawn, FromGuest, GuestSize, NewPictures, PictureId, Reader, ToGuest, VERSION, read_message, write_message};
use super::pictures::{CpuDrawing, GuestPictures, pictures_of};
use super::{Address, VARIABLE};

/// The longest this program waits, at its start, for the outer one to be there.
const LONGEST_CONNECT: Duration = Duration::from_millis(500);

/// And for it to answer. It does so in less than a millisecond, but while the
/// program that was inside before is still ending: that one has three seconds.
const LONGEST_ANSWER: Duration = Duration::from_secs(4);

/// How long this program may take to save and end once the outer one is gone. Then
/// its process is ended, whatever it does. The outer one waits a little longer.
const LONGEST_GOODBYE: Duration = Duration::from_secs(3);

/// How long after a frame the next one is drawn while the outer program shows
/// none: its window is minimized, or another tab of it is in view.
///
/// Needed so what this program does over time goes on (a timer, a download's
/// progress) with next to no work for a picture nobody sees.
const UNSEEN_FRAME_GAP: Duration = Duration::from_millis(100);

/// The program this one runs inside.
pub(crate) struct Outer {
    connection: Arc<TcpStream>,
    told: Receiver<Told>,
    /// How many counted messages were heard (`ToGuest::is_counted`).
    heard: u64,
    /// This program draws into the outer one's pictures: it has no window of
    /// its own.
    is_inside: bool,
    size: Option<GuestSize>,
    /// The newest set of pictures.
    set: Option<u32>,
    /// Pictures the outer program made that this one's GPU has not opened: it
    /// has not started yet, or draws its next frame soon.
    new_pictures: Option<NewPictures>,
    pictures: Option<GuestPictures>,
    /// The one of `new_pictures` that the CPU draws, until the GPU has started.
    on_cpu: Option<CpuDrawing>,
    /// The pictures this program may draw into, those let go first at the front.
    free: Vec<FreePicture>,
    /// A frame found none it can draw into: none is due before one is let go.
    is_waiting_for_picture: bool,
    frames: FrameTurn,
    /// What the outer program was told last.
    cursor_told: MouseCursor,
    caret_told: Option<[f32; 4]>,
    holds_mouse_told: bool,
    is_following_page_files_told: bool,
    is_at_rest_told: bool,
    /// How many counted messages the last picture shows.
    heard_in_picture: Option<u64>,
    /// The CPU drew the last picture.
    is_last_on_cpu: bool,
}

/// What the connection's thread hands the loop.
pub(crate) enum Told {
    Message(ToGuest),
    /// The outer program ended, or wants this one to.
    Gone,
}

/// A picture the outer program does not show.
struct FreePicture {
    picture: PictureId,
    /// Its GPU reads it until its fence is at this.
    read_until: u64,
}

/// A picture to draw into: the top left `size` pixels of `texture`.
pub(crate) struct PictureToDraw {
    pub(crate) texture: wgpu::Texture,
    pub(crate) size: GuestSize,
    picture: PictureId,
    read_until: u64,
}

impl Outer {
    /// Looks whether this program was started inside another one, and connects
    /// to it. `wake` is called when the outer program said something.
    ///
    /// Costs one look at the environment in a program that was not. A program
    /// that this one starts is not inside.
    ///
    /// Returns `None` for a program of its own, also when the outer program does
    /// not answer or wants another one: this one then opens a window. An outer
    /// program that is gone before it answered ends this one (`Told::Gone`).
    pub(crate) fn find(wake: impl Fn() + Send + 'static) -> Option<Outer> {
        let variable: String = std::env::var_os(VARIABLE)?.into_string().ok()?;
        #[cfg(windows)]
        // SAFETY: Windows itself guards the environment against two threads at
        // once; other systems do not, and there it stays.
        unsafe {
            std::env::remove_var(VARIABLE)
        };
        let address: Address = Address::parse(&variable)?;
        match connect(&address) {
            Ok(from_outer) => Outer::of_connection(from_outer, wake),
            Err(why) => {
                log::warn!("TURBODOT_INSIDE the outer program does not answer, a window of its own opens: {why}");
                None
            }
        }
    }

    fn of_connection(from_outer: BufReader<Reader>, wake: impl Fn() + Send + 'static) -> Option<Outer> {
        let connection: Arc<TcpStream> = from_outer.get_ref().0.clone();
        let (tell, told) = mpsc::channel();
        let hear = move || {
            let (mut from_outer, mut line): (BufReader<Reader>, Vec<u8>) = (from_outer, Vec::new());
            while let Some(message) = read_message(&mut from_outer, &mut line) {
                let _ = tell.send(Told::Message(message));
                wake();
            }
            let _ = tell.send(Told::Gone);
            wake();
            // The loop ends the program. One that hangs would be left with
            // nobody to see it.
            std::thread::sleep(LONGEST_GOODBYE);
            std::process::exit(1);
        };
        std::thread::Builder::new().name("turbodot-outer".to_string()).spawn(hear).ok()?;
        Some(Outer { connection, told, heard: 0, is_inside: true, size: None, set: None, new_pictures: None, pictures: None, on_cpu: None, free: Vec::new(), is_waiting_for_picture: false, frames: FrameTurn::default(), cursor_told: MouseCursor::Arrow, caret_told: None, holds_mouse_told: false, is_following_page_files_told: false, is_at_rest_told: false, heard_in_picture: None, is_last_on_cpu: false })
    }

    /// Whether this program draws into the outer one's pictures, and not into a
    /// window of its own.
    pub(crate) fn is_inside(&self) -> bool {
        self.is_inside
    }

    /// How large the outer program wants this one. `None`: it has not said.
    pub(crate) fn size(&self) -> Option<GuestSize> {
        self.size
    }

    /// The next thing the outer program said that the loop has a part in; what
    /// is about the pictures alone is done here, and asks for a frame.
    pub(crate) fn take_told(&mut self) -> Option<Told> {
        loop {
            let message: ToGuest = match self.told.try_recv().ok()? {
                Told::Message(message) => message,
                Told::Gone => return Some(Told::Gone),
            };
            if message.is_counted() {
                self.heard += 1;
            }
            match message {
                ToGuest::Welcome | ToGuest::NotYou => {}
                ToGuest::Seen => self.frames.seen(),
                ToGuest::Free { set, picture, after } => {
                    if self.set == Some(set) {
                        self.is_waiting_for_picture = false;
                        self.free.push(FreePicture { picture, read_until: after });
                    }
                }
                ToGuest::Size(size) => {
                    self.size = Some(size);
                    self.draw_at_once();
                }
                ToGuest::Pictures(new) => {
                    self.set = Some(new.set);
                    self.free = pictures_of(&new).map(|picture| FreePicture { picture, read_until: 0 }).collect();
                    self.is_waiting_for_picture = false;
                    self.on_cpu = None;
                    self.new_pictures = Some(new);
                    self.draw_at_once();
                }
                other => return Some(Told::Message(other)),
            }
        }
    }

    /// Says that something changed: a frame is due.
    pub(crate) fn ask_for_frame(&mut self) {
        self.frames.is_asked = true;
    }

    /// A frame for pictures or a size the outer program has none of yet: it
    /// waits for nothing.
    fn draw_at_once(&mut self) {
        self.frames.seen();
        self.frames.is_asked = true;
    }

    /// When the frame that was asked for is drawn; `None` when none was, or the
    /// outer program still has every picture. It says so when that changes, and
    /// that wakes the loop.
    pub(crate) fn frame_due_at(&self, now: Instant) -> Option<Instant> {
        self.frames.due_at(now).filter(|_| !self.is_waiting_for_picture)
    }

    /// The loop draws the frame that was asked for. One that draws nothing, for
    /// want of a GPU or a picture, counts too: the loop does not turn without
    /// rest.
    pub(crate) fn frame_begins(&mut self) {
        self.frames.is_asked = false;
        self.frames.drawn(Instant::now());
    }

    /// The picture this frame draws into, in `format`. `None`: the outer program
    /// has made none yet, or none of this program's size.
    pub(crate) fn picture_to_draw(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> Option<PictureToDraw> {
        if let Some(new) = self.new_pictures.take() {
            self.open_pictures(device, &new, format);
        }
        let (size, pictures): (GuestSize, &GuestPictures) = (self.size?, self.pictures.as_ref()?);
        if !pictures.has_room_for(size.size_px()) {
            return None;
        }
        let Some(place) = self.free.iter().position(|free| pictures.texture(free.picture).is_some()) else {
            self.wait_for_picture();
            return None;
        };
        let FreePicture { picture, read_until } = self.free.remove(place);
        let texture: wgpu::Texture = self.pictures.as_ref()?.texture(picture)?.clone();
        Some(PictureToDraw { texture, size, picture, read_until })
    }

    /// Opens `new` in place of the pictures before, or tells the outer program
    /// why this one cannot.
    fn open_pictures(&mut self, device: &wgpu::Device, new: &NewPictures, format: wgpu::TextureFormat) {
        // First: the ones before are closed before the new ones take their room.
        self.pictures = None;
        self.on_cpu = None;
        match GuestPictures::open(device, new, format) {
            Ok(pictures) => self.pictures = Some(pictures),
            Err(why) => self.tell(&FromGuest::CannotOpen { set: new.set, why }),
        }
    }

    /// Submits `encoder`, whose pass draws `to`, and tells the outer program.
    pub(crate) fn submit(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: wgpu::CommandEncoder, to: PictureToDraw) {
        let Some(pictures) = self.pictures.as_ref() else { return };
        let drawn: Drawn = pictures.submit((device, queue), encoder, to.picture, to.read_until, to.size);
        self.tell_drawn(drawn, false);
    }

    /// How large a picture the CPU draws for this frame, while this program has
    /// no GPU. `None`: as `picture_to_draw`.
    pub(crate) fn size_to_draw_on_cpu(&mut self) -> Option<WholeSizePx> {
        let size: WholeSizePx = self.size?.size_px();
        if self.on_cpu.is_none() {
            self.on_cpu = CpuDrawing::open(self.new_pictures.as_ref()?);
        }
        if !self.on_cpu.as_ref()?.has_room_for(size) {
            return None;
        }
        if !self.free.iter().any(|free| free.picture == PictureId::Memory) {
            self.wait_for_picture();
            return None;
        }
        Some(size)
    }

    /// Hands `bgrx`, drawn for `size_to_draw_on_cpu`, to the outer program.
    pub(crate) fn hand_over_from_cpu(&mut self, bgrx: &[u8]) {
        let (Some(size), Some(on_cpu)) = (self.size, self.on_cpu.as_ref()) else { return };
        let drawn: Drawn = on_cpu.hand_over(bgrx, size);
        self.free.retain(|free| free.picture != PictureId::Memory);
        self.tell_drawn(drawn, true);
    }

    fn tell_drawn(&mut self, mut drawn: Drawn, is_on_cpu: bool) {
        drawn.heard = self.heard;
        self.heard_in_picture = Some(self.heard);
        self.is_last_on_cpu = is_on_cpu;
        self.is_at_rest_told = false;
        self.frames.drawn(Instant::now());
        self.tell(&FromGuest::Drawn(drawn));
    }

    /// The outer program has every picture: the frame is still to be drawn, once
    /// one is let go.
    fn wait_for_picture(&mut self) {
        self.is_waiting_for_picture = true;
        self.frames.is_unseen = false;
        self.frames.is_asked = true;
    }

    /// The loop waits for something to happen: the last picture is up to date.
    /// One the CPU drew is not while the GPU's is to come, unless
    /// `is_gpu_refused`: this PC has none.
    pub(crate) fn tell_at_rest(&mut self, is_gpu_refused: bool) {
        if (!self.is_last_on_cpu || is_gpu_refused) && !self.is_at_rest_told && !self.frames.is_asked && self.heard_in_picture == Some(self.heard) {
            self.is_at_rest_told = true;
            self.tell(&FromGuest::AtRest { heard: self.heard });
        }
    }

    pub(crate) fn tell_cursor(&mut self, cursor: MouseCursor) {
        if self.cursor_told != cursor {
            self.cursor_told = cursor;
            self.tell(&FromGuest::Cursor(cursor));
        }
    }

    /// `caret`: its left, top, width and height, in device pixels.
    pub(crate) fn tell_caret(&mut self, caret: Option<[f32; 4]>) {
        if self.caret_told != caret {
            self.caret_told = caret;
            self.tell(&FromGuest::Caret(caret));
        }
    }

    pub(crate) fn tell_holds_mouse(&mut self, holds_mouse: bool) {
        if self.holds_mouse_told != holds_mouse {
            self.holds_mouse_told = holds_mouse;
            self.tell(&FromGuest::HoldsMouse(holds_mouse));
        }
    }

    /// Tells whether this program's pages follow their `.gogo` files, when
    /// that is another answer than the last.
    ///
    /// Needed by an outer program that says which saves show in this one
    /// (Storvald's "Hot reload: On for Gogo only"): only this program knows.
    pub(crate) fn tell_follows_page_files(&mut self, is_following_page_files: bool) {
        if self.is_following_page_files_told != is_following_page_files {
            self.is_following_page_files_told = is_following_page_files;
            self.tell(&FromGuest::FollowsPageFiles(is_following_page_files));
        }
    }

    /// This program goes on in a window of its own, or comes back from it.
    /// `tell_place` tells the outer program, once it is so.
    pub(crate) fn set_inside(&mut self, is_inside: bool) {
        self.is_inside = is_inside;
        self.draw_at_once();
    }

    pub(crate) fn tell_place(&mut self) {
        self.tell(&FromGuest::InOwnWindow(!self.is_inside));
    }

    /// Says that this program has saved and writes nothing any more: the outer one
    /// starts another at once (`start::Saved::let_go`).
    pub(crate) fn tell_saved(&mut self) {
        self.tell(&FromGuest::Saved);
    }

    /// An error: the outer program is gone, and the connection's thread says so.
    fn tell(&mut self, message: &FromGuest) {
        let _ = write_message(&mut &*self.connection, message);
    }
}

/// Connects to the outer program and says the word.
///
/// Returns the connection, closed already when the outer program is gone; or
/// why this program is not inside.
fn connect(address: &Address) -> io::Result<BufReader<Reader>> {
    let mut connection: TcpStream = TcpStream::connect_timeout(&address.socket().into(), LONGEST_CONNECT)?;
    connection.set_nodelay(true)?;
    connection.set_read_timeout(Some(LONGEST_ANSWER))?;
    write_message(&mut connection, &FromGuest::Hello { word: address.word.clone(), version: VERSION, process_id: std::process::id() })?;
    let mut from_outer: BufReader<Reader> = BufReader::new(Reader(Arc::new(connection)));
    let has_answer: bool = match from_outer.fill_buf() {
        Ok(answer) => !answer.is_empty(),
        Err(why) if matches!(why.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Err(why),
        Err(_) => false,
    };
    // With none, whoever reads next finds the end of the connection.
    if has_answer && read_message(&mut from_outer, &mut Vec::new()) != Some(ToGuest::Welcome) {
        return Err(io::Error::other("it wants another program"));
    }
    from_outer.get_ref().0.set_read_timeout(None)?;
    Ok(from_outer)
}

/// Whose turn it is: this program draws a frame when one was asked for and the
/// outer program has shown the one before.
///
/// Needed because nothing else paces it: a window's frame waits for the
/// screen, and the mouse alone sends a thousand messages a second.
#[derive(Default)]
struct FrameTurn {
    is_asked: bool,
    /// The outer program has not shown the last picture yet.
    is_unseen: bool,
    drawn_at: Option<Instant>,
}

impl FrameTurn {
    fn drawn(&mut self, now: Instant) {
        self.is_unseen = true;
        self.drawn_at = Some(now);
    }

    fn seen(&mut self) {
        self.is_unseen = false;
    }

    fn due_at(&self, now: Instant) -> Option<Instant> {
        let unseen_until: Option<Instant> = self.drawn_at.filter(|_| self.is_unseen).map(|drawn_at| drawn_at + UNSEEN_FRAME_GAP);
        self.is_asked.then(|| unseen_until.unwrap_or(now).max(now))
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, TcpListener};
    use std::process::{Command, Stdio};

    use super::super::{Guest, GuestPlace};
    use super::*;
    use crate::Waker;

    /// A program the outer one does not want is one of its own; one whose outer
    /// program is gone before it answers is not.
    #[test]
    fn a_program_that_is_not_wanted_differs_from_one_left_alone() {
        let answer = |answer: Option<ToGuest>| {
            let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let address: Address = Address::new(listener.local_addr().unwrap().port());
            let outer = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let _: Option<FromGuest> = read_message(&mut BufReader::new(&stream), &mut Vec::new());
                if let Some(answer) = answer {
                    write_message(&mut stream, &answer).unwrap();
                }
            });
            let connection: io::Result<BufReader<Reader>> = connect(&address);
            outer.join().unwrap();
            connection
        };
        assert!(answer(Some(ToGuest::Welcome)).is_ok());
        assert!(answer(Some(ToGuest::NotYou)).is_err());
        let mut left: BufReader<Reader> = answer(None).expect("the outer program was there");
        assert_eq!(read_message::<ToGuest>(&mut left, &mut Vec::new()), None, "and is gone");
    }

    /// Red when the outer program waits for the end of another program that this
    /// one started, and that knows nothing of it: with a handle from
    /// `try_clone`.
    #[test]
    fn the_connection_ends_with_this_program() {
        if std::env::var_os(VARIABLE).is_some() {
            // The program inside, which is this test again.
            let _outer: Outer = Outer::find(|| ()).expect("the test is the outer program");
            let mut goes_on: Command = if cfg!(windows) { Command::new("ping") } else { Command::new("sleep") };
            goes_on.args(if cfg!(windows) { &["-n", "31", "127.0.0.1"][..] } else { &["30"] }).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            #[expect(clippy::zombie_processes, reason = "it outlives this one")]
            goes_on.spawn().unwrap();
            return;
        }
        let mut program: Command = Command::new(std::env::current_exe().unwrap());
        program.args(["--exact", "inside::outer::tests::the_connection_ends_with_this_program"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let guest: Guest = Guest::start(program, Waker::with_no_loop()).unwrap();
        let start: Instant = Instant::now();
        while guest.is_running() && start.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(guest.process_id().is_some(), "it was inside");
        assert_eq!(guest.place(), GuestPlace::Ended { exit_code: Some(0) });
    }

    /// A frame is drawn once the outer program showed the one before, or ten
    /// times a second while it shows none, and never when none was asked for.
    #[test]
    fn a_frame_waits_until_the_one_before_was_shown() {
        let start: Instant = Instant::now();
        let mut frames: FrameTurn = FrameTurn::default();
        assert_eq!(frames.due_at(start), None, "none was asked for");
        frames.is_asked = true;
        assert_eq!(frames.due_at(start), Some(start), "the first one at once");
        frames.drawn(start);
        let soon: Instant = start + Duration::from_millis(1);
        assert_eq!(frames.due_at(soon), Some(start + UNSEEN_FRAME_GAP), "not shown yet");
        frames.seen();
        assert_eq!(frames.due_at(soon), Some(soon));
        frames.drawn(start);
        let late: Instant = start + Duration::from_secs(1);
        assert_eq!(frames.due_at(late), Some(late), "nobody looks: a frame at last");
    }
}
