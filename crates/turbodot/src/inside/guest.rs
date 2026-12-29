//! `Guest`: a program that runs inside this one.

use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::process::{ChildStderr, ChildStdin, ChildStdout, Command};
use std::sync::mpsc::Sender;
use std::sync::{Arc, MutexGuard, WaitTimeoutResult};
use std::time::{Duration, Instant};

use gogo_ui::{Buttons, Key, MOUSE_ID, Mods, MouseCursor, Phase, PointPx, PointerSample, PxPerEpx, RectPx, WholeSizePx};

use super::guest_link::{Link, News, Next};
use super::message::{Drawn, GuestSize, PictureId, PointerAt, ToGuest};
use super::pictures::{OuterPictures, Way};
use super::process::Process;
use super::{Address, VARIABLE};
use crate::Waker;
use crate::picture::{Buf_Straight_Srgb_4xU8_RGBA, Picture};

/// The longest a frame of this program waits for the guest to answer what was
/// sent to it, and only when its last answer took no longer.
///
/// Needed so a drag in the guest shows in the same frame as it would in the
/// guest's own window: its picture of the frame before knows nothing of the
/// mouse since.
const LONGEST_WAIT: Duration = Duration::from_millis(4);

/// How the TurboDot a program inside was built with differs from the one of
/// the program around it (`Guest::another_version`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnotherVersion {
    /// The program inside was built with an older TurboDot.
    Older,
    /// The program inside was built with a newer TurboDot.
    Newer,
}

/// Where a guest is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuestPlace {
    /// Its process runs, and no program of it is inside yet. One that is no
    /// TurboDot program stays here: it never says that it is inside.
    Starting,
    /// It draws into pictures of this program.
    Inside,
    /// It is in a window of its own (`Guest::detach`).
    InOwnWindow,
    /// The program that was inside is gone, and the command that started it
    /// still runs: it may start one again, and that one takes its place.
    Waiting,
    /// The process of the command is gone. `exit_code`: the one it ended with;
    /// `None` when it is not known.
    Ended { exit_code: Option<i32> },
}

/// Another TurboDot program that runs inside this one: a process of its own,
/// which draws into pictures this program shows and hears the mouse and the
/// keys from it.
///
/// A page shows one in a box with `GuestBox`. By hand:
///
/// ```text
/// let mut guest = Guest::start(Command::new("notes.exe"), host.waker())?;
/// guest.resize(WholeSizePx::new(1280, 800), PxPerEpx(1.0));
/// // each frame, before it is drawn:
/// guest.update(gpu.device, gpu.queue);
/// if let Some(picture) = guest.picture() { /* draw picture.texture */ }
/// ```
///
/// The guest is any TurboDot program, built the normal way. It draws when
/// something moves in it or was sent to it, no faster than `update` is called
/// in frames that are shown. While nobody calls it (a tab that is not in view)
/// a guest that moves draws ten times a second. No call waits for it but
/// `update`, 4 ms at most and only when the guest was that quick the last time:
/// one that hangs or crashed holds nothing up.
///
/// The command may be another program that starts the guest, ends it and starts
/// it again (a tool that builds it): `GuestPlace::Waiting` in between, with the
/// last picture in place until the new one has drawn. The new one has the size,
/// the keyboard and the mouse as the one before had them, and is in a window of
/// its own if that one was.
///
/// Dropped, it ends the guest, as closing its window would, with no question to
/// its user (`close` asks). It has three seconds to save and end. Then it is
/// killed, and so is a command that goes on without its program. The end of this
/// program ends the guest too.
///
/// WARNING: a command that starts its program again must end when its standard
/// input does (`Stdio::piped()`): nothing else tells it that this program is
/// gone.
pub struct Guest {
    link: Arc<Link>,
    /// Where messages go to the program that is inside.
    to_program: Option<Sender<ToGuest>>,
    /// Part of the names of what the two programs share.
    word: String,
    /// The size asked for (`resize`), and the one the guest was told.
    size: Option<GuestSize>,
    size_told: Option<GuestSize>,
    /// A set of this size could not be made: not tried again before the size
    /// changes.
    size_refused: Option<GuestSize>,
    /// How many sets were made.
    set_count: u32,
    /// How many counted messages the program was sent (`ToGuest::is_counted`).
    sent: u64,
    kept: KeptForNext,
    showing: Option<Showing>,
    picture_count: u64,
    /// The program's GPU has drawn a texture. Until then its CPU draws, into
    /// memory.
    has_gpu_drawn: bool,
    /// Since when the guest has had all of so many counted messages, and may
    /// draw: until the picture that shows them.
    asked: Option<(Instant, u64)>,
    /// Its last answer took no longer than `LONGEST_WAIT`.
    is_quick: bool,
}

/// The guest's picture as this program shows it, until the next one is taken.
pub struct GuestPicture<'a> {
    /// The guest is in the top left `size` pixels of it. Around that is the
    /// color the guest has behind its pages.
    ///
    /// Not sRGB-decoded: it holds the colors as the screen takes them.
    pub texture: &'a wgpu::Texture,
    pub size: WholeSizePx,
    pub px_per_epx: PxPerEpx,
}

/// A picture of the guest, and the set it is of.
struct Showing {
    pictures: Arc<OuterPictures>,
    texture: wgpu::Texture,
    drawn: Drawn,
}

/// What the next program is told that comes in place of this one.
struct KeptForNext {
    is_focused: bool,
    /// `detach` was said last, not `attach`.
    is_detached: bool,
    /// Where the mouse is over the guest.
    mouse_at: Option<PointerAt>,
    /// The program has drawn, and was told of `mouse_at` after that.
    ///
    /// Needed because a program with no page laid out yet has nothing under the
    /// mouse, and lights nothing until the next move.
    is_mouse_told: bool,
    /// The mouse's buttons that are down.
    held: Buttons,
    /// Those of them that were pressed on the program before.
    ///
    /// Needed so the new one hears no press of its own from them: a press that
    /// made a program crash would do so again and again.
    held_before: Buttons,
}

impl KeptForNext {
    /// The buttons a program hears of when `held` are down.
    fn buttons_for_program(&mut self, held: Buttons) -> Buttons {
        self.held = held;
        self.held_before = self.held_before.without(self.held_before.without(held));
        held.without(self.held_before)
    }
}

impl Guest {
    /// Starts `command` as a guest: the program itself, or one that starts it.
    /// `wake` is called when a picture of it came or something else about it is
    /// new: `host.waker()`.
    ///
    /// Returns why the program could not be started.
    pub fn start(mut command: Command, wake: Waker) -> Result<Guest, String> {
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|why| format!("no connection for the program: {why}"))?;
        let port: u16 = listener.local_addr().map_err(|why| why.to_string())?.port();
        let address: Address = Address::new(port);
        command.env(VARIABLE, address.variable());
        let name: String = command.get_program().to_string_lossy().into_owned();
        let process: Process = Process::start(command).map_err(|why| format!("{name}: {why}"))?;
        let word: String = address.word.clone();
        let link: Arc<Link> = Link::start(process, listener, address.word, wake)?;
        let kept: KeptForNext = KeptForNext { is_focused: true, is_detached: false, mouse_at: None, is_mouse_told: false, held: Buttons::NONE, held_before: Buttons::NONE };
        Ok(Guest { link, to_program: None, word, size: None, size_told: None, size_refused: None, set_count: 0, sent: 0, kept, showing: None, picture_count: 0, has_gpu_drawn: false, asked: None, is_quick: false })
    }

    pub fn place(&self) -> GuestPlace {
        self.link.news().place
    }

    /// Whether the process of its command has not ended.
    pub fn is_running(&self) -> bool {
        !matches!(self.place(), GuestPlace::Ended { .. })
    }

    /// The process id of the program that is inside, or was last: another one
    /// than that of `command` when that starts it. `None` before the first.
    pub fn process_id(&self) -> Option<u32> {
        self.link.news().process_id
    }

    /// How the program's TurboDot differs from this one, when the program was
    /// built with a version that says other things, so that it can't be shown
    /// here: it is a program of its own, in a window of its own. `None`: it
    /// was built with one that says the same.
    ///
    /// Needed to tell its user why the box stays empty, and which of the two
    /// programs to update: `place` is `Starting`, or `Waiting`.
    pub fn another_version(&self) -> Option<AnotherVersion> {
        self.link.news().another_version
    }

    /// The standard input of `command`, when that said `Stdio::piped()`. The
    /// second call gives `None`.
    pub fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.link.process.lock().unwrap().child_mut().stdin.take()
    }

    /// What it writes to its standard output, when `command` said
    /// `Stdio::piped()`. The second call gives `None`.
    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.link.process.lock().unwrap().child_mut().stdout.take()
    }

    /// As `take_stdout`, of its standard error.
    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.link.process.lock().unwrap().child_mut().stderr.take()
    }

    // ---- Its picture --------------------------------------------------------

    /// Makes the guest `size` device pixels large, `px_per_epx` of them an epx.
    /// It hears of it at the next `update`, and draws anew.
    ///
    /// Until its new picture is there, `picture` is the one of the old size.
    pub fn resize(&mut self, size: WholeSizePx, px_per_epx: PxPerEpx) {
        self.size = Some(GuestSize::new(size, px_per_epx));
    }

    /// Takes the newest picture the guest drew. Call it in each frame that
    /// shows the guest, before the pass that draws it: in `Page::before_draw`.
    ///
    /// WARNING: with one and the same device and queue at each call.
    ///
    /// Returns whether `picture` is another one now.
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        self.meet_new_program();
        self.make_pictures_for_size(device, queue);
        if self.size_told != self.size
            && let Some(size) = self.size
        {
            self.send(ToGuest::Size(size));
            self.size_told = Some(size);
        }
        let is_new: bool = self.take_picture(queue);
        if self.messages_not_shown() == 0 {
            return is_new;
        }
        self.asked.get_or_insert((Instant::now(), self.sent));
        if self.is_quick {
            self.wait_for_answer();
        }
        self.take_picture(queue) || is_new
    }

    /// Makes the newest picture the guest drew the one `picture` gives, and lets
    /// the guest draw the next.
    ///
    /// Returns whether there was a new one.
    fn take_picture(&mut self, queue: &wgpu::Queue) -> bool {
        let Some(Next { pictures, drawn, came_at }) = self.link.news().next.take() else { return false };
        let Some(texture) = pictures.texture(drawn.picture) else { return false };
        if let Some((asked_at, _)) = self.asked.take_if(|(_, sent)| *sent <= drawn.heard) {
            self.is_quick = came_at.saturating_duration_since(asked_at) <= LONGEST_WAIT;
        }
        self.picture_count += 1;
        let before: Option<Showing> = self.showing.replace(Showing { pictures, texture, drawn });
        let showing: &Showing = self.showing.as_ref().expect("set in the line before");
        if showing.drawn.picture != PictureId::Memory && !std::mem::replace(&mut self.has_gpu_drawn, true) {
            showing.pictures.let_memory_go();
        }
        // One of an older set is not drawn into any more, and one in memory was
        // copied.
        if let Some(before) = before.filter(|before| before.pictures.set == showing.pictures.set && before.drawn.picture != PictureId::Memory) {
            let after: u64 = before.pictures.let_go(queue);
            self.send(ToGuest::Free { set: before.drawn.set, picture: before.drawn.picture, after });
        }
        self.send(ToGuest::Seen);
        if !std::mem::replace(&mut self.kept.is_mouse_told, true)
            && let Some(mouse_at) = self.kept.mouse_at
        {
            let buttons: Buttons = self.kept.buttons_for_program(self.kept.held);
            self.send(ToGuest::Pointer(PointerAt { buttons, ..mouse_at }));
        }
        true
    }

    /// Waits for the picture that shows all that was sent, `LONGEST_WAIT` at
    /// most.
    fn wait_for_answer(&mut self) {
        let sent: u64 = self.sent;
        let is_to_come = |news: &mut News| news.place == GuestPlace::Inside && news.next.as_ref().is_none_or(|next| next.drawn.heard < sent);
        let waited: WaitTimeoutResult = self.link.picture_came.wait_timeout_while(self.link.news(), LONGEST_WAIT, is_to_come).unwrap().1;
        self.is_quick = !waited.timed_out();
    }

    /// How many pictures the guest has shown: nothing in it has moved while this
    /// stays the same.
    pub fn picture_count(&self) -> u64 {
        self.picture_count
    }

    /// The guest's picture as the last `update` found it; `None` before the
    /// first one. It stays when the guest ends or goes to its own window.
    pub fn picture(&self) -> Option<GuestPicture<'_>> {
        let showing: &Showing = self.showing.as_ref()?;
        Some(GuestPicture { texture: &showing.texture, size: showing.drawn.size.size_px(), px_per_epx: PxPerEpx(showing.drawn.size.px_per_epx) })
    }

    /// The pixels of `picture`.
    ///
    /// WARNING: waits for the GPU: for a test, or for an agent that looks at
    /// the guest, not for each frame.
    ///
    /// Returns why there are none.
    pub fn read_picture(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Picture, String> {
        let picture: GuestPicture<'_> = self.picture().ok_or("the program has drawn nothing yet")?;
        let mut bytes: Vec<u8> = crate::gpu::read_back(device, queue, picture.texture, picture.size)?;
        if picture.texture.format() == wgpu::TextureFormat::Bgra8Unorm {
            for pixel in bytes.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        crate::gpu::straight_from_premul(&mut bytes);
        Ok(Picture { width: picture.size.w, height: picture.size.h, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: bytes.into_boxed_slice() } })
    }

    /// Whether `picture` shows all that was sent to the guest and nothing moves
    /// in it any more.
    ///
    /// Needed by a test or an agent that presses a button in it and then looks:
    /// `update` and ask, until it is so.
    pub fn is_at_rest(&self) -> bool {
        let news: MutexGuard<'_, News> = self.link.news();
        self.size == self.size_told && news.at_rest_since == Some(self.sent) && news.next.is_none()
    }

    /// How many of the messages the guest answers with a frame `picture` does
    /// not show yet: a size, a move of the mouse, a key. 0: it is up to date,
    /// though something may still move in it.
    ///
    /// Needed to measure how far behind the guest is.
    pub fn messages_not_shown(&self) -> u64 {
        self.sent - self.showing.as_ref().map_or(0, |showing| showing.drawn.heard)
    }

    /// Test instrument: the pictures go through memory, as they do where the two
    /// programs can open no texture together. Call it before the first `update`.
    pub fn debug_share_through_memory(&mut self) {
        self.link.news().way = Way::Memory;
    }

    /// Test instrument: whether the pictures come with no copy.
    pub fn debug_shares_textures(&self) -> bool {
        self.showing.as_ref().is_some_and(|showing| showing.drawn.picture != PictureId::Memory)
    }

    /// Test instrument: `picture` as the guest wrote it into memory, for a test
    /// with no GPU. Once `is_at_rest`. `None`: it is a texture.
    pub fn debug_read_from_memory(&self) -> Option<Picture> {
        let Showing { pictures, drawn, .. } = self.showing.as_ref().filter(|showing| showing.drawn.picture == PictureId::Memory)?;
        let bytes: Vec<u8> = pictures.debug_read_memory(drawn)?;
        Some(Picture { width: drawn.size.width_px, height: drawn.size.height_px, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: bytes.into_boxed_slice() } })
    }

    fn make_pictures_for_size(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(size) = self.size.filter(|size| self.to_program.is_some() && self.size_refused != Some(*size)) else { return };
        let way: Way = {
            let news: MutexGuard<'_, News> = self.link.news();
            if news.pictures.as_ref().is_some_and(|pictures| pictures.serves(size.size_px())) {
                return;
            }
            news.way
        };
        self.set_count += 1;
        match OuterPictures::make((device, queue), &self.word, self.set_count, size.size_px(), way, !self.has_gpu_drawn) {
            Ok((pictures, new)) => {
                // First here, then there: a picture of the set may come at once.
                self.link.news().pictures = Some(Arc::new(pictures));
                self.send(ToGuest::Pictures(new));
            }
            Err(why) => {
                log::warn!("TURBODOT_INSIDE {why}");
                self.size_refused = Some(size);
            }
        }
    }

    // ---- What its user does -------------------------------------------------

    /// One sample of a pointer over the guest: `sample` as a box hears it
    /// (`on:pointer=`), its place given anew in the guest's own device pixels.
    /// For a mouse with no button down that is `on:hover=`, with
    /// `Phase::Move`.
    pub fn pointer(&mut self, phase: Phase, sample: &PointerSample, at: PointPx) {
        self.meet_new_program();
        if phase == Phase::Down {
            self.let_guest_come_to_front();
        }
        let PointerSample { finger, tool, pressure, mods, .. } = *sample;
        let mut told: PointerAt = PointerAt { phase, finger, tool, x_px: at.x.0, y_px: at.y.0, buttons: Buttons::NONE, pressure, mods };
        // A finger's sample says that the primary button is down.
        if finger == MOUSE_ID {
            self.kept.mouse_at = Some(PointerAt { phase: Phase::Move, ..told });
            told.buttons = self.kept.buttons_for_program(if phase == Phase::Cancel { Buttons::NONE } else { sample.buttons });
        }
        self.send(ToGuest::Pointer(told));
    }

    /// The mouse is over the guest no more.
    pub fn mouse_left(&mut self) {
        self.kept.mouse_at = None;
        self.send(ToGuest::MouseLeft);
    }

    /// The mouse the guest holds (`wants_mouse_held`) moved by so many of its
    /// own counts (`PointerSample::mouse_counts`).
    pub fn held_mouse_moved(&mut self, counts: (f32, f32), buttons: Buttons, mods: Mods) {
        self.meet_new_program();
        let buttons: Buttons = self.kept.buttons_for_program(buttons);
        self.send(ToGuest::HeldMouse { dx: counts.0, dy: counts.1, buttons, mods });
    }

    /// A turn of the wheel at `at`, in the guest's own device pixels.
    /// `notches` above 0: away from the user.
    pub fn wheel(&mut self, at: PointPx, notches: f32, mods: Mods) {
        self.send(ToGuest::Wheel { x_px: at.x.0, y_px: at.y.0, notches, mods });
    }

    /// A turn of the wheel sideways, or two fingers that go left or right on a
    /// touchpad. `notches` above 0: to what is at the left.
    pub fn wheel_sideways(&mut self, at: PointPx, notches: f32) {
        self.send(ToGuest::WheelSideways { x_px: at.x.0, y_px: at.y.0, notches });
    }

    /// Two fingers on a touchpad went `factor` times as far apart.
    pub fn pinch(&mut self, at: PointPx, factor: f32) {
        self.send(ToGuest::Pinch { x_px: at.x.0, y_px: at.y.0, factor });
    }

    /// Files were dropped on the guest at `at`, or nobody knows where.
    ///
    /// Gotcha: one whose path is no Unicode text is left out, with a line in the
    /// log.
    pub fn give_files(&mut self, files: &[PathBuf], at: Option<PointPx>) {
        let mut paths: Vec<String> = Vec::with_capacity(files.len());
        for file in files {
            match file.to_str() {
                Some(path) => paths.push(path.to_string()),
                None => log::warn!("TURBODOT_INSIDE the program inside does not get {}: its path is no Unicode text", file.display()),
            }
        }
        self.send(ToGuest::Files { files: paths, at_px: at.map(|at| (at.x.0, at.y.0)) });
    }

    /// A key. The guest copies and pastes by itself, with the PC's own
    /// clipboard.
    pub fn key(&mut self, key: Key, mods: Mods) {
        self.let_guest_come_to_front();
        self.send(ToGuest::Key { key, mods });
    }

    /// Letters an input method has not decided on yet: they show at the guest's
    /// caret, in place of those before. `text` ends them.
    pub fn compose(&mut self, text: &str) {
        self.send(ToGuest::Composing(text.to_string()));
    }

    /// Where the guest's caret is, in its own device pixels: the OS shows its
    /// choices there while letters are composed. `None`: nothing is typed in.
    pub fn caret(&self) -> Option<RectPx> {
        self.link.news().caret
    }

    /// Text that comes with no key: the letters an input method has decided on.
    /// Empty: the person gave up those of `compose`.
    pub fn text(&mut self, text: &str) {
        self.send(ToGuest::Text(text.to_string()));
    }

    /// Says whether the guest has the keyboard. It hears a loss as a program
    /// does whose window loses it (`Page::focus_lost`).
    pub fn set_focused(&mut self, is_focused: bool) {
        self.kept.is_focused = is_focused;
        self.send(ToGuest::Focused(is_focused));
    }

    /// The cursor the guest wants the mouse to show over it.
    pub fn cursor(&self) -> MouseCursor {
        self.link.news().cursor
    }

    /// True while the guest's pages follow their `.gogo` files: a save of one
    /// shows in it with no new start. False for a guest built with a TurboDot
    /// that does not say.
    pub fn is_following_page_files(&self) -> bool {
        self.link.news().is_following_page_files
    }

    /// Whether the guest wants the mouse for itself, hidden and held in place,
    /// as a page does with `capture_mouse=true`.
    pub fn wants_mouse_held(&self) -> bool {
        self.link.news().holds_mouse
    }

    // ---- Its life -----------------------------------------------------------

    /// Asks the guest to close, as the close button of a window does. A page of
    /// it may say no and ask its user first (`Page::may_close`). With no program
    /// inside, nobody is asked.
    pub fn close(&mut self) {
        self.send(ToGuest::AskToClose);
    }

    /// Has the program inside save what its user made and end, with no question
    /// asked. For a command that starts it again (`Guest::start`): the next one
    /// comes inside too.
    ///
    /// Returns whether a program is there to hear it.
    pub fn end_program(&mut self) -> bool {
        self.link.end_program()
    }

    /// Ends the guest, as a drop of it does.
    ///
    /// Returns what tells when it is gone: the program inside may still save.
    pub fn end(self) -> GuestEnd {
        GuestEnd(self.link.clone())
    }

    /// Moves the guest into a window of its own. It goes on as it is.
    pub fn detach(&mut self) {
        self.let_guest_come_to_front();
        self.kept.is_detached = true;
        self.send(ToGuest::OpenWindow);
    }

    /// Takes the guest back inside from its own window.
    pub fn attach(&mut self) {
        self.kept.is_detached = false;
        self.send(ToGuest::CloseWindow);
        // Its own window said another thing meanwhile.
        self.send(ToGuest::Focused(self.kept.is_focused));
    }

    /// Tells the program inside; with none there, nobody.
    fn send(&mut self, message: ToGuest) {
        self.meet_new_program();
        let Some(to_program) = &self.to_program else { return };
        if message.is_counted() {
            self.sent += 1;
        }
        // An error: the program has ended, and `place` says so.
        let _ = to_program.send(message);
    }

    /// Tells a program that has just connected how things stand. Its size and
    /// its pictures it hears of at the next `update`, and of the mouse once it
    /// has drawn.
    fn meet_new_program(&mut self) {
        let Some(to_program) = self.link.news().new_program.take() else { return };
        self.to_program = Some(to_program);
        self.sent = 0;
        self.size_told = None;
        self.has_gpu_drawn = false;
        self.asked = None;
        self.is_quick = false;
        if let Some(showing) = &mut self.showing {
            // The picture is of the program before.
            showing.drawn.heard = 0;
        }
        self.kept.is_mouse_told = false;
        self.kept.held_before = self.kept.held;
        if self.kept.is_detached {
            self.detach();
        }
        self.send(ToGuest::Focused(self.kept.is_focused));
    }

    /// Lets the guest put a window in front of this program's: a dialog for a
    /// file, or its own window.
    ///
    /// Needed on Windows, which lets only the program in front do that. It
    /// holds until the user's next click or key, so it is said again at each.
    fn let_guest_come_to_front(&self) {
        #[cfg(windows)]
        if let Some(process_id) = self.process_id() {
            // SAFETY: a number is handed over; a refusal changes nothing.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(process_id) };
        }
    }
}

/// Tells when a guest is gone that was told to end (`Guest::end`).
///
/// Needed by who builds the guest's program anew: Windows lets nobody write over
/// the file of a program that runs.
#[derive(Clone)]
pub struct GuestEnd(Arc<Link>);

impl GuestEnd {
    /// Whether it has saved what its user made: another one can start that reads
    /// it. The guest's waker wakes this program when that comes true.
    pub fn has_saved(&self) -> bool {
        self.0.has_saved()
    }

    /// Whether nothing of it runs any more, a few seconds after the end began at
    /// the latest. The waker wakes this program for that too.
    pub fn is_over(&self) -> bool {
        self.0.is_over()
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        self.link.end();
    }
}
