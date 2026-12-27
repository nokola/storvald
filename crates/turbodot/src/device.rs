//! The OS calls the loop makes (`Device`): the touch log, the OS's
//! events, the keyboard and its text, the clipboard, the screen's
//! readings, emoji, the park's waits, and what pages ask of the device
//! (`turbodot::PlatformAsk`: a photo, a folder, a save, a share, a link).
//! Android's
//! are TurboDot's `Android`; the PC has a stand-in (`DesktopDevice`).
//!
//! Needed so the loop reaches the OS through the engine's calls alone,
//! while an app's own services (its calls into its own Java, say) stay
//! the app's.
//!
//! Rule: the calls speak the OS's own units (physical pixels, the OS's
//! folders); the loop converts.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use gogo_ui::{Phase, PointPx, Px, PxPerDp, Tool};
use crate::SharedImage;
use crate::orientation::SetOrientation;
use crate::picture::{Buf_Straight_Srgb_4xU8_RGBA, Picture};

use crate::android::{DecodedImage, PlatformEvent, PlatformTouch, SaveResult};
pub use crate::device_facts::{DeviceFacts, LocalDate, Os};

/// The file a device keeps an answer in until the app takes it
/// (`Device::pending_completion`): Android's Java keeps the same name.
const PENDING_COMPLETION_FILE: &str = "turbodot_pending_completion.txt";

/// Android's permission a gallery save needs on Android 9 and older.
#[cfg(target_os = "android")]
const WRITE_EXTERNAL_STORAGE: &str = "android.permission.WRITE_EXTERNAL_STORAGE";

/// MotionEvent's actions, as `debug_dispatch_touch` takes them.
const ACTION_DOWN: i32 = 0;
const ACTION_UP: i32 = 1;
const ACTION_MOVE: i32 = 2;
const ACTION_CANCEL: i32 = 3;

/// What a dialog of the device takes from the loop that opens it
/// (`Device::pick_folder`, `Device::pick_file`).
///
/// Needed so the dialog belongs to the program's window, and so its
/// answer reaches a loop that sleeps until the user acts.
#[derive(Clone, Copy)]
pub struct DialogHost<'a> {
    /// The program's window: the dialog stays over it, and the window
    /// takes no input until the dialog closes. `None`: a loop with no
    /// window yet, a test.
    pub window: Option<&'a winit::window::Window>,
    /// Wakes the loop: the device calls it once the answer is among
    /// its events (`Device::drain_events`). `None`: a loop that keeps
    /// turning while a page waits (`Program::is_waiting_for_path`).
    pub wake: Option<&'a crate::hooks::Waker>,
}

impl DialogHost<'_> {
    /// No window and no waker: a test's, a loop's before its window.
    pub const NONE: DialogHost<'static> = DialogHost { window: None, wake: None };
}

/// Which of the device's two dialogs is open (`DesktopDevice`).
#[cfg_attr(not(feature = "dialogs"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathDialog {
    Folder,
    File,
}

/// Device the loop runs on: facts a page reads too (`DeviceFacts`,
/// `host.device`) and the OS's calls, which only the loop makes.
pub trait Device: DeviceFacts {
    /// "android" / "windows": for log lines.
    fn name(&self) -> &'static str;

    /// The folder the engine keeps its files in: a GPU driver's verdict,
    /// a crash's note, a dev build's page files. Android: the external
    /// files folder; the PC: the folder its maker named.
    fn data_dir(&self) -> PathBuf;

    // ---- The screen's readings ----------------------------------------------

    /// Device pixels per dp, as the OS says: Android's dpi / 160.
    ///
    /// Returns `None` when the OS has no such notion (the PC lays out at
    /// the window's OS scale).
    fn dp_scale(&self) -> Option<PxPerDp> {
        None
    }

    /// The orientation the app ASKED the OS for (Android
    /// `requestedOrientation`), never the live rotation, which Android
    /// does not report there; the screen's measure reads it once.
    ///
    /// Returns `None` when it cannot be answered yet (Java's side is not
    /// up), or the OS has no such notion (the PC).
    fn set_orientation(&self) -> Option<SetOrientation> {
        None
    }

    // ---- The OS's events ----------------------------------------------------

    /// Everything the OS finished since the last frame. The loop drains it
    /// once a frame and hands it to the hooks; producers may queue from
    /// any thread.
    fn drain_events(&self) -> Vec<PlatformEvent> {
        Vec::new()
    }

    // ---- What a page asks (`turbodot::PlatformAsk`) -------------------------

    /// Opens the device's gallery. The answer comes as
    /// `PlatformEvent::SelectImageCompleted`, an empty path when the user
    /// picked none.
    ///
    /// Needed by every device, so none is left out: a page that asked
    /// waits for the answer.
    fn select_image(&self);

    /// Opens the device's camera. The answer comes as
    /// `PlatformEvent::CaptureCameraCompleted`, an empty path when the user
    /// took none.
    ///
    /// Needed by every device: as `select_image`.
    fn capture_camera(&self);

    /// The permission a gallery save needs the user's yes to now (Android
    /// 9 and older), by its OS name.
    ///
    /// Returns `None` when a save needs none.
    fn save_permission(&self) -> Option<&'static str> {
        None
    }

    /// Asks the user for `permission`, by its OS name. The answer comes as
    /// `PlatformEvent::PermissionResult`.
    fn request_permission(&self, _permission: &str) {}

    /// Opens the device's dialog for a folder, titled `title`. The
    /// answer comes as `PlatformEvent::FolderPicked`, from any thread,
    /// and `dialog.wake` is called after it.
    ///
    /// WARNING: never waits for the user: the loop goes on drawing while
    /// the dialog is open.
    ///
    /// Returns false when the device opens no dialog for it: the page
    /// that asked is then answered "none" at once, by the caller.
    fn pick_folder(&self, _title: &str, _dialog: &DialogHost<'_>) -> bool {
        false
    }

    /// Opens the device's dialog for a file whose extension is one of
    /// `extensions` (no dot; empty: every file). The answer comes as
    /// `PlatformEvent::FilePicked`. As `pick_folder`.
    ///
    /// Returns false when the device opens no dialog for it.
    fn pick_file(&self, _title: &str, _extensions: &[String], _dialog: &DialogHost<'_>) -> bool {
        false
    }

    /// Saves `bytes` as `file_name` in the gallery's album `album`. The
    /// answer comes as `PlatformEvent::SaveImageCompleted`.
    ///
    /// Needed by every device: as `select_image`.
    fn save_image_to_gallery(&self, file_name: &str, mime_type: &str, album: &str, bytes: &[u8]);

    /// Saves `bytes` as `file_name` in a place the user picks in the
    /// device's own picker. The answer comes as
    /// `PlatformEvent::SaveImageCompleted`.
    ///
    /// Needed by every device: as `select_image`.
    fn save_image_to_chosen_place(&self, file_name: &str, mime_type: &str, bytes: &[u8]);

    /// Opens the share sheet for the picture at `path` (a file's path, or
    /// a save's `content://` address).
    fn share_image(&self, _path: &str, _mime_type: &str, _subject: &str, _body: &str) {}

    /// Opens a mail to `to` with the app's log attached; where the device
    /// cannot attach a log, a plain mail.
    fn mail_log(&self, _to: &str, _subject: &str, _body: &str) {}

    /// Opens `url` in what the OS opens it with: a browser, the mail app.
    fn open_url(&self, _url: &str) {}

    /// Opens the store's page of the app whose id is `app_id`.
    fn open_store_page(&self, _app_id: &str) {}

    /// Sends the app to the background, as the home key does.
    fn move_to_background(&self) {}

    /// Holds the screen in the rotation it shows now, or lets it turn.
    fn lock_orientation(&self, _is_locked: bool) {}

    /// Turns the screen with a crossfade in place of the OS's animation,
    /// or with the OS's own again.
    fn set_rotation_crossfade(&self, _is_on: bool) {}

    // ---- What came while the app was not running ----------------------------

    /// The answer of a save, a pick or a shot the app has not taken yet,
    /// as its kind and fields on lines (`SAVE`, result, path, error;
    /// `SELECT` or `CAMERA`, path, rotation). "" when there is none.
    ///
    /// Needed because the OS may end the app while its gallery, camera or
    /// picker of a place is open: the answer then comes to a new run of
    /// the app, before the loop listens.
    fn pending_completion(&self) -> String {
        String::new()
    }

    /// Forgets the answer `pending_completion` gave: the app took it.
    fn acknowledge_completion(&self) {}

    /// True when the OS made the app again after it ended it in the
    /// background: the app brings back the pages the user left.
    fn was_recreated(&self) -> bool {
        false
    }

    /// The photo another app shared into this one ("share", "open with"),
    /// once per share.
    ///
    /// Returns `None` when nothing was shared since the last call.
    fn shared_image(&self) -> Option<SharedImage> {
        None
    }

    // ---- Helpers ---------------------------------------------------------------

    /// Reads the picture at `path`, its long side at most
    /// `dimension_limit` (0: any), with no full-size copy in memory
    /// (Android's own decoder).
    ///
    /// Returns `None` when the device has no such reader or it failed: the
    /// app reads the file itself then.
    fn decode_image_downscaled(&self, _path: &str, _dimension_limit: u32) -> Option<DecodedImage> {
        None
    }

    // ---- The touch log ------------------------------------------------------

    /// Whether the OS logs every touch sample the screen takes (Android
    /// packs several into one MotionEvent): the loop then takes them with
    /// `take_touch_samples` and reads no touch from winit.
    fn has_touch_log(&self) -> bool {
        false
    }

    /// Takes every touch sample the screen took since the last call into
    /// `into`, oldest first. The loop calls it at a frame's start.
    ///
    /// Needed because winit hands on one place per Android touch event and
    /// no time: a slider or a pan got a part of the finger's samples, each
    /// stamped when the app got to it. Here a page gets every sample with
    /// the time the screen took it.
    fn take_touch_samples(&self, _into: &mut Vec<PlatformTouch>) {}

    /// Test instrument: one synthetic touch through the entry real fingers
    /// take (Android: the activity's dispatchTouchEvent), so a fixture
    /// checks the whole log without a finger.
    fn debug_dispatch_touch(&self, _action: i32, _x: f32, _y: f32) {}

    // ---- The soft keyboard and the clipboard -------------------------------

    /// Raises or dismisses the soft keyboard. The loop calls it when a
    /// field gains or loses the caret.
    ///
    /// Needed because a phone has no other way to type into a field. The
    /// PC: a hardware keyboard, nothing to do.
    fn show_soft_keyboard(&self, _is_shown: bool) {}

    /// Seeds the IME's text from the focused field (text and selection; a
    /// collapsed selection is the caret) when the field takes the caret,
    /// so backspace and autocorrect act on the real text. The PC: no IME,
    /// nothing to do.
    fn ime_seed(&self, _text: &str, _start: usize, _end: usize) {}

    /// Puts `text` on the system clipboard (a field's Ctrl+C or Ctrl+X).
    fn clipboard_set(&self, _text: &str) {}

    /// The system clipboard's text.
    ///
    /// Gotcha: Android 10 and later let only the focused app read it; a
    /// paste is the user's act in the focused app, so that always holds
    /// here.
    ///
    /// Returns `None` when the clipboard is empty, holds no text, or
    /// cannot be read.
    fn clipboard_get(&self) -> Option<String> {
        None
    }

    /// The picture on the system clipboard. Asked for when a person pastes
    /// and there is no text on it.
    fn clipboard_picture(&self) -> Option<Picture> {
        None
    }

    /// The files on the system clipboard, copied in Explorer or Finder. Empty
    /// when it holds none.
    fn clipboard_files(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    // ---- Emoji --------------------------------------------------------------

    /// The OS's own emoji font files, in the order to try them: the text
    /// engine shapes emoji against the first that loads, so a box measures
    /// the way the OS paints it. The PC: none (the OS scan or swash's own
    /// fallback serves).
    fn emoji_font_files(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    /// Paints one emoji cluster (`text`) at font size `size` with the
    /// OS's own text stack: the keyboard's emoji, on every Android version
    /// and phone maker.
    ///
    /// Returns `None` when there is no painter (the PC: swash paints
    /// COLRv0 and bitmap emoji itself) or nothing was drawn.
    fn render_color_glyph(&self, _text: &str, _size: Px) -> Option<gogo_text::HostColorGlyph> {
        None
    }

    // ---- The park's waits ---------------------------------------------------

    /// Whether the loop's thread may block until the user acts (the idle
    /// park). The PC idles through its event loop instead.
    fn can_wait_for_user_activity(&self) -> bool {
        false
    }

    /// Blocks the CALLING thread until the user acts, for as long as it
    /// takes (the park's cold stage). The PC: returns at once.
    fn wait_for_user_activity(&self) {}

    /// Blocks the CALLING thread until the user acts or `timeout_ms` ends
    /// (-1 = no end).
    ///
    /// Returns whether the user acted; the PC returns true at once.
    fn wait_for_user_activity_or_timeout(&self, _timeout_ms: i32) -> bool {
        true
    }

    /// The app handled the rotation the sensor listener predicted: the
    /// park may block again.
    fn confirm_handled_orientation_change(&self) {}

    /// Test instrument: a synthetic DOWN and CANCEL touch after `delay_ms`,
    /// through the OS, alive while the loop is parked.
    fn debug_wake_after_ms(&self, _delay_ms: i32) {}
}

/// Today's date by the OS's clock and time zone: `DeviceFacts::local_date`
/// of a device that runs on a real OS.
pub fn local_date_now() -> LocalDate {
    let now: jiff::ZonedDateTime = jiff::ZonedDateTime::now();
    LocalDate { year: now.year(), month: now.month(), day: now.day() }
}

/// The PC's stand-in: the clipboard through the OS, links through the OS,
/// a folder and a file through the OS's own dialog (cargo feature
/// `dialogs`), saves as files under its folder, and a touch log that only
/// `debug_dispatch_touch` writes. winit is the PC's source of touch
/// (`has_touch_log` is false), so the loop never reads that log; a
/// fixture does.
///
/// What a PC has no shape for (the gallery, the camera, a share sheet, a
/// store) logs, and a gallery or a camera answers that the user picked
/// none.
pub struct DesktopDevice {
    data_dir: PathBuf,
    /// Samples `debug_dispatch_touch` logged, until `take_touch_samples`.
    touch_samples: Mutex<Vec<PlatformTouch>>,
    /// Answers the stand-in made, until `drain_events`. Shared with a
    /// dialog's thread, which adds its answer.
    events: Arc<Mutex<Vec<PlatformEvent>>>,
    /// The dialog that is open now, until its thread has its answer.
    #[cfg_attr(not(feature = "dialogs"), allow(dead_code))]
    open_dialog: Arc<Mutex<Option<PathDialog>>>,
    /// What `was_recreated` says (`as_recreated`).
    is_recreated: bool,
    start: Instant,
}

impl DesktopDevice {
    /// A stand-in whose files live in `data_dir`, which its maker makes:
    /// the engine's, and the saves (`Pictures/<album>`, `SaveAs`).
    pub fn new(data_dir: PathBuf) -> DesktopDevice {
        DesktopDevice { data_dir, touch_samples: Mutex::new(Vec::new()), events: Arc::new(Mutex::new(Vec::new())), open_dialog: Arc::new(Mutex::new(None)), is_recreated: false, start: Instant::now() }
    }

    /// The stand-in, as Android's device after the OS ended the app in
    /// the background: `was_recreated` says yes.
    ///
    /// Needed to try on a PC the pages that come back, where no OS ends
    /// the app.
    pub fn as_recreated(self) -> DesktopDevice {
        DesktopDevice { is_recreated: true, ..self }
    }

    fn emit(&self, event: PlatformEvent) {
        self.events.lock().unwrap().push(event);
    }

    /// Opens `asked` as the OS's dialog for a folder or a file, on a
    /// thread of its own, which adds the answer to `events` and wakes
    /// the loop.
    ///
    /// Needed on a thread because the dialog stays open as long as the
    /// user likes, and the loop must draw meanwhile.
    ///
    /// Gotcha: one dialog at a time. A second ask of the same kind opens
    /// none: the open dialog's answer is its answer. A second ask of the
    /// other kind is refused.
    ///
    /// Returns false when no dialog is or will be open for the ask.
    #[cfg(all(feature = "dialogs", not(target_os = "android")))]
    fn open_path_dialog(&self, kind: PathDialog, mut asked: rfd::AsyncFileDialog, dialog: &DialogHost<'_>) -> bool {
        {
            let mut open = self.open_dialog.lock().unwrap();
            if let Some(open_kind) = *open {
                return open_kind == kind;
            }
            *open = Some(kind);
        }
        if let Some(window) = dialog.window {
            asked = asked.set_parent(window);
        }
        // Made here, on the loop's thread: macOS opens a dialog from its
        // main thread only. The thread below waits for it alone.
        let answer: std::pin::Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>> = match kind {
            PathDialog::Folder => Box::pin(asked.pick_folder()),
            PathDialog::File => Box::pin(asked.pick_file()),
        };
        let (events, open, wake) = (self.events.clone(), self.open_dialog.clone(), dialog.wake.cloned());
        let spawned = std::thread::Builder::new().name("turbodot-dialog".to_string()).spawn(move || {
            let path: Option<PathBuf> = pollster::block_on(answer).map(|picked| picked.path().to_path_buf());
            *open.lock().unwrap() = None;
            events.lock().unwrap().push(match kind {
                PathDialog::Folder => PlatformEvent::FolderPicked { path },
                PathDialog::File => PlatformEvent::FilePicked { path },
            });
            if let Some(wake) = wake {
                wake.wake();
            }
        });
        if let Err(e) = &spawned {
            log::warn!("TURBODOT_PLATFORM dialog thread: {e}");
            *self.open_dialog.lock().unwrap() = None;
        }
        spawned.is_ok()
    }

    /// Writes `bytes` as `folder/file_name`, keeps the answer as Android's
    /// Java does (`pending_completion`), then answers.
    fn save_into(&self, folder: &Path, file_name: &str, bytes: &[u8]) {
        let path: PathBuf = folder.join(file_name);
        let (result, path, error): (SaveResult, String, String) = match std::fs::create_dir_all(folder).and_then(|_| std::fs::write(&path, bytes)) {
            Ok(()) => (SaveResult::Ok, path.to_string_lossy().into_owned(), String::new()),
            Err(e) => (SaveResult::Failed, String::new(), e.to_string()),
        };
        let kept: String = format!("SAVE\n{}\n{}\n{}", result as i32, path.replace('\n', " "), error.replace('\n', " "));
        let _ = std::fs::write(self.data_dir.join(PENDING_COMPLETION_FILE), kept);
        self.emit(PlatformEvent::SaveImageCompleted { result, path, error });
    }
}

/// `text` as it goes into an address: every byte but letters, digits and
/// `-_.~` as `%XX`.
fn escape_for_url(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// A mail to `to` as an address the OS opens in its mail app.
fn mailto_url(to: &str, subject: &str, body: &str) -> String {
    format!("mailto:{to}?subject={}&body={}", escape_for_url(subject), escape_for_url(body))
}

/// Google Play's page of the app whose id is `app_id`, on the web: a
/// PC's store page.
#[cfg(not(target_os = "android"))]
fn store_page_url(app_id: &str) -> String {
    format!("https://play.google.com/store/apps/details?id={app_id}")
}

/// Hands `url` to what the OS opens it with. Windows' `rundll32 url.dll`
/// takes the address as one argument, so `&` in a `mailto:` needs no
/// quoting, and it ends as soon as the handler starts.
#[cfg(not(target_os = "android"))]
fn open_url_with_os(url: &str) {
    let opener: Option<(&str, &[&str])> = if cfg!(windows) {
        Some(("rundll32", &["url.dll,FileProtocolHandler"]))
    } else if cfg!(target_os = "macos") {
        Some(("open", &[]))
    } else if cfg!(target_os = "linux") {
        Some(("xdg-open", &[]))
    } else {
        None
    };
    let Some((program, first)) = opener else {
        log::info!("TURBODOT_PLATFORM open_url (no opener here): {url}");
        return;
    };
    match std::process::Command::new(program).args(first).arg(url).status() {
        Ok(_) => log::info!("TURBODOT_PLATFORM open_url: {url}"),
        Err(e) => log::warn!("TURBODOT_PLATFORM open_url {url}: {e}"),
    }
}

/// The machine's memory in MB, from Windows.
///
/// Returns `None` when the call fails, and off Windows.
#[cfg(windows)]
fn physical_memory_mb() -> Option<u32> {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, memory_load: 0, total_phys: 0, avail_phys: 0, total_page_file: 0, avail_page_file: 0, total_virtual: 0, avail_virtual: 0, avail_extended_virtual: 0 };
    // SAFETY: the struct is the documented MEMORYSTATUSEX layout with its
    // length set; the call writes only inside it.
    let is_ok: bool = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    is_ok.then(|| u32::try_from(status.total_phys / (1024 * 1024)).unwrap_or(u32::MAX))
}

#[cfg(not(windows))]
fn physical_memory_mb() -> Option<u32> {
    None
}

/// `MemTotal:` of Linux's `/proc/meminfo` in MB: Android's memory.
///
/// Returns `None` when the file cannot be read.
#[cfg(target_os = "android")]
fn proc_mem_total_mb() -> Option<u32> {
    let text: String = std::fs::read_to_string("/proc/meminfo").map_err(|e| log::warn!("TURBODOT_PLATFORM MemTotal read failed: {e}")).ok()?;
    // "MemTotal: 7283376 kB"
    let line: &str = text.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kb: u64 = line.split_ascii_whitespace().nth(1)?.parse().ok()?;
    u32::try_from(kb / 1024).ok()
}

impl DeviceFacts for DesktopDevice {
    fn local_date(&self) -> LocalDate {
        local_date_now()
    }

    fn system_memory_mb(&self) -> Option<u32> {
        physical_memory_mb()
    }

    /// Windows' own setting, as it is now. On another OS half a second: winit
    /// does not say it.
    #[cfg(windows)]
    fn double_click_time(&self) -> std::time::Duration {
        // SAFETY: it takes nothing, and returns a number.
        let ms: u32 = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
        std::time::Duration::from_millis(u64::from(ms))
    }

    /// Windows' "Animation effects" switch, as it is now. On another OS
    /// nothing is read.
    #[cfg(windows)]
    fn os_motion(&self) -> gogo_ui::OsMotion {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut is_animated: i32 = 1;
        // SAFETY: for this action the call writes one BOOL through the
        // pointer, which is to a local of that size.
        let is_read: bool = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut is_animated).cast(), 0) } != 0;
        if is_read && is_animated == 0 { gogo_ui::OsMotion::Less } else { gogo_ui::OsMotion::Full }
    }
}

impl Device for DesktopDevice {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn data_dir(&self) -> PathBuf {
        self.data_dir.clone()
    }

    fn drain_events(&self) -> Vec<PlatformEvent> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    fn select_image(&self) {
        log::info!("TURBODOT_PLATFORM select_image: no gallery on a PC, answering none picked");
        self.emit(PlatformEvent::SelectImageCompleted { path: String::new(), exif_degrees: 0 });
    }

    fn capture_camera(&self) {
        log::info!("TURBODOT_PLATFORM capture_camera: no camera on a PC, answering none taken");
        self.emit(PlatformEvent::CaptureCameraCompleted { path: String::new(), exif_degrees: 0 });
    }

    #[cfg(all(feature = "dialogs", not(target_os = "android")))]
    fn pick_folder(&self, title: &str, dialog: &DialogHost<'_>) -> bool {
        self.open_path_dialog(PathDialog::Folder, rfd::AsyncFileDialog::new().set_title(title), dialog)
    }

    #[cfg(all(feature = "dialogs", not(target_os = "android")))]
    fn pick_file(&self, title: &str, extensions: &[String], dialog: &DialogHost<'_>) -> bool {
        let mut asked: rfd::AsyncFileDialog = rfd::AsyncFileDialog::new().set_title(title);
        if !extensions.is_empty() {
            asked = asked.add_filter(extensions.join(", "), extensions);
        }
        self.open_path_dialog(PathDialog::File, asked, dialog)
    }

    fn save_image_to_gallery(&self, file_name: &str, _mime_type: &str, album: &str, bytes: &[u8]) {
        self.save_into(&self.data_dir.join("Pictures").join(album), file_name, bytes);
    }

    fn save_image_to_chosen_place(&self, file_name: &str, _mime_type: &str, bytes: &[u8]) {
        // No picker of a place: `SaveAs` is the place chosen.
        self.save_into(&self.data_dir.join("SaveAs"), file_name, bytes);
    }

    fn share_image(&self, path: &str, mime_type: &str, subject: &str, _body: &str) {
        log::info!("TURBODOT_PLATFORM share_image (no share sheet on a PC): {path} {mime_type} \"{subject}\"");
    }

    #[cfg(not(target_os = "android"))]
    fn mail_log(&self, to: &str, subject: &str, body: &str) {
        // No log to attach on a PC: a plain mail.
        open_url_with_os(&mailto_url(to, subject, body));
    }

    #[cfg(not(target_os = "android"))]
    fn open_url(&self, url: &str) {
        open_url_with_os(url);
    }

    #[cfg(not(target_os = "android"))]
    fn open_store_page(&self, app_id: &str) {
        if app_id.is_empty() {
            log::warn!("TURBODOT_PLATFORM open_store_page: no app id, no page to open");
            return;
        }
        open_url_with_os(&store_page_url(app_id));
    }

    fn move_to_background(&self) {
        log::info!("TURBODOT_PLATFORM move_to_background: nothing to do on a PC");
    }

    fn pending_completion(&self) -> String {
        std::fs::read_to_string(self.data_dir.join(PENDING_COMPLETION_FILE)).unwrap_or_default()
    }

    fn acknowledge_completion(&self) {
        let _ = std::fs::remove_file(self.data_dir.join(PENDING_COMPLETION_FILE));
    }

    fn was_recreated(&self) -> bool {
        self.is_recreated
    }

    fn take_touch_samples(&self, into: &mut Vec<PlatformTouch>) {
        into.append(&mut self.touch_samples.lock().unwrap());
    }

    fn debug_dispatch_touch(&self, action: i32, x: f32, y: f32) {
        // One sample as Android's touch log would log it: finger 0, the
        // time since start, a finger's pressure.
        let phase: Phase = match action {
            ACTION_DOWN => Phase::Down,
            ACTION_MOVE => Phase::Move,
            ACTION_UP => Phase::Up,
            ACTION_CANCEL => Phase::Cancel,
            _ => return,
        };
        let time_secs: f64 = self.start.elapsed().as_secs_f64();
        self.touch_samples.lock().unwrap().push(PlatformTouch { phase, finger: 0, window_px: PointPx::new(x, y), time_secs, pressure: 1.0, tool: Tool::Finger });
    }

    #[cfg(not(target_os = "android"))]
    fn clipboard_set(&self, text: &str) {
        // A fresh arboard handle per call: the calls are user keystrokes,
        // never per frame, and a kept handle would hold the OS clipboard
        // open for the app's whole life.
        match arboard::Clipboard::new().and_then(|mut c| c.set_text(text.to_string())) {
            Ok(()) => {}
            Err(e) => log::warn!("TURBODOT_CLIPBOARD set: {e}"),
        }
    }

    #[cfg(not(target_os = "android"))]
    fn clipboard_get(&self) -> Option<String> {
        match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(t) if !t.is_empty() => Some(t),
            Ok(_) => None,
            Err(e) => {
                log::warn!("TURBODOT_CLIPBOARD get: {e}");
                None
            }
        }
    }

    /// An error is the usual case: the clipboard holds something else.
    #[cfg(not(target_os = "android"))]
    fn clipboard_files(&self) -> Vec<PathBuf> {
        arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get().file_list()).unwrap_or_default()
    }

    #[cfg(not(target_os = "android"))]
    fn clipboard_picture(&self) -> Option<Picture> {
        let picture = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_image()).inspect_err(|e| log::info!("TURBODOT_CLIPBOARD picture: {e}")).ok()?;
        let (width, height): (u32, u32) = (picture.width.try_into().ok()?, picture.height.try_into().ok()?);
        let mut bytes: Vec<u8> = picture.bytes.into_owned();
        // Some programs leave the fourth byte of a pixel empty: read as
        // written, the whole picture would be see-through.
        if bytes.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
            bytes.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel[3] = 255);
        }
        Some(Picture { width, height, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: bytes.into_boxed_slice() } })
    }
}

#[cfg(target_os = "android")]
impl DeviceFacts for crate::android::Android {
    fn local_date(&self) -> LocalDate {
        local_date_now()
    }

    fn system_memory_mb(&self) -> Option<u32> {
        proc_mem_total_mb()
    }

    fn system_language(&self) -> Option<String> {
        crate::android::Android::lang(self)
    }

    fn is_touch_device(&self) -> bool {
        true
    }

    /// Android's "Remove animations" (an animator scale of 0), as it is
    /// now. `OsMotion::Full` when the plugin does not answer.
    fn os_motion(&self) -> gogo_ui::OsMotion {
        if crate::android::Android::is_less_motion_asked(self) { gogo_ui::OsMotion::Less } else { gogo_ui::OsMotion::Full }
    }
}

#[cfg(target_os = "android")]
impl Device for crate::android::Android {
    fn name(&self) -> &'static str {
        "android"
    }

    fn data_dir(&self) -> PathBuf {
        crate::android::Android::data_dir(self)
    }

    fn dp_scale(&self) -> Option<PxPerDp> {
        crate::android::Android::dp_scale(self)
    }

    fn set_orientation(&self) -> Option<SetOrientation> {
        // ActivityInfo.SCREEN_ORIENTATION_* → the words the orientation
        // resolver speaks; anything else behaves as Sensor.
        let code: i32 = self.requested_orientation()?;
        Some(match code {
            0 => SetOrientation::Landscape,
            1 => SetOrientation::Portrait,
            6 => SetOrientation::SensorLandscape,
            7 => SetOrientation::SensorPortrait,
            8 => SetOrientation::ReverseLandscape,
            9 => SetOrientation::ReversePortrait,
            _ => SetOrientation::Sensor,
        })
    }

    fn drain_events(&self) -> Vec<PlatformEvent> {
        crate::android::Android::drain_events(self)
    }

    fn select_image(&self) {
        crate::android::Android::select_image(self);
    }

    fn capture_camera(&self) {
        crate::android::Android::capture_camera(self);
    }

    fn save_permission(&self) -> Option<&'static str> {
        // Android 10 (API 29) and later save to the gallery with no
        // permission.
        let is_needed: bool = self.sdk_int() < 29 && !self.has_permission(WRITE_EXTERNAL_STORAGE);
        is_needed.then_some(WRITE_EXTERNAL_STORAGE)
    }

    fn request_permission(&self, permission: &str) {
        crate::android::Android::request_permission(self, permission);
    }

    fn save_image_to_gallery(&self, file_name: &str, mime_type: &str, album: &str, bytes: &[u8]) {
        crate::android::Android::save_image_to_gallery(self, file_name, mime_type, album, bytes);
    }

    fn save_image_to_chosen_place(&self, file_name: &str, mime_type: &str, bytes: &[u8]) {
        crate::android::Android::save_image_to_chosen_place(self, file_name, mime_type, bytes);
    }

    fn share_image(&self, path: &str, mime_type: &str, subject: &str, body: &str) {
        crate::android::Android::share_image(self, path, mime_type, subject, body);
    }

    fn mail_log(&self, to: &str, subject: &str, body: &str) {
        if !crate::android::Android::mail_log(self, to, subject, body) {
            // The log could not be started: a plain mail.
            crate::android::Android::open_url(self, &mailto_url(to, subject, body));
        }
    }

    fn open_url(&self, url: &str) {
        crate::android::Android::open_url(self, url);
    }

    fn open_store_page(&self, app_id: &str) {
        crate::android::Android::open_store_page(self, app_id);
    }

    fn move_to_background(&self) {
        crate::android::Android::move_to_background(self);
    }

    fn lock_orientation(&self, is_locked: bool) {
        crate::android::Android::lock_orientation(self, is_locked);
    }

    fn set_rotation_crossfade(&self, is_on: bool) {
        crate::android::Android::set_rotation_crossfade(self, is_on);
    }

    fn pending_completion(&self) -> String {
        crate::android::Android::pending_completion_if_any(self)
    }

    fn acknowledge_completion(&self) {
        crate::android::Android::acknowledge_completion(self);
    }

    fn was_recreated(&self) -> bool {
        crate::android::Android::was_recreated(self)
    }

    fn shared_image(&self) -> Option<SharedImage> {
        crate::android::Android::shared_image_if_any(self)
    }

    fn decode_image_downscaled(&self, path: &str, dimension_limit: u32) -> Option<DecodedImage> {
        crate::android::Android::decode_image_downscaled(self, path, dimension_limit)
    }

    fn has_touch_log(&self) -> bool {
        true
    }

    fn take_touch_samples(&self, into: &mut Vec<PlatformTouch>) {
        crate::android::Android::take_touch_samples(self, into);
    }

    fn debug_dispatch_touch(&self, action: i32, x: f32, y: f32) {
        crate::android::Android::debug_dispatch_touch(self, action, x, y);
    }

    fn show_soft_keyboard(&self, is_shown: bool) {
        crate::android::Android::show_soft_keyboard(self, is_shown);
    }

    fn ime_seed(&self, text: &str, start: usize, end: usize) {
        crate::android::Android::ime_seed(self, text, start, end);
    }

    fn clipboard_set(&self, text: &str) {
        crate::android::Android::clipboard_set(self, text);
    }

    fn clipboard_get(&self) -> Option<String> {
        crate::android::Android::clipboard_get(self)
    }

    fn emoji_font_files(&self) -> Vec<PathBuf> {
        crate::android::Android::emoji_font_files(self)
    }

    fn render_color_glyph(&self, text: &str, size: Px) -> Option<gogo_text::HostColorGlyph> {
        crate::android::Android::render_color_glyph(self, text, size)
    }

    fn can_wait_for_user_activity(&self) -> bool {
        true
    }

    fn wait_for_user_activity(&self) {
        crate::android::Android::wait_for_user_activity(self);
    }

    fn wait_for_user_activity_or_timeout(&self, timeout_ms: i32) -> bool {
        crate::android::Android::wait_for_user_activity_or_timeout(self, timeout_ms)
    }

    fn confirm_handled_orientation_change(&self) {
        crate::android::Android::confirm_handled_orientation_change(self);
    }

    fn debug_wake_after_ms(&self, delay_ms: i32) {
        crate::android::Android::debug_wake_after_ms(self, delay_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mail_s_address_escapes_all_but_plain_letters() {
        assert_eq!(mailto_url("help@example.com", "Save failed: 60.0", "a&b=c\nd"), "mailto:help@example.com?subject=Save%20failed%3A%2060.0&body=a%26b%3Dc%0Ad");
        assert_eq!(escape_for_url("é"), "%C3%A9");
    }

    /// A PC save writes its file, keeps the answer as Android's Java does,
    /// and answers with the file's path.
    #[test]
    fn a_pc_save_writes_the_file_keeps_the_answer_and_answers() {
        let dir: PathBuf = std::env::temp_dir().join(format!("turbodot_device_save_{}", std::process::id()));
        let device: DesktopDevice = DesktopDevice::new(dir.clone());
        device.save_image_to_gallery("a.jpg", "image/jpeg", "Album", &[1, 2, 3]);
        let path: PathBuf = dir.join("Pictures").join("Album").join("a.jpg");
        assert_eq!(std::fs::read(&path).unwrap(), [1, 2, 3]);
        assert_eq!(device.pending_completion(), format!("SAVE\n0\n{}\n", path.to_string_lossy()));
        assert_eq!(device.drain_events(), [PlatformEvent::SaveImageCompleted { result: SaveResult::Ok, path: path.to_string_lossy().into_owned(), error: String::new() }]);
        device.acknowledge_completion();
        assert_eq!(device.pending_completion(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
