//! The pages' asks of the device, carried out (`PlatformAsk`),
//! and the device's answers handed to the page that asked
//! (`DeviceAsks`).
//!
//! Needed so a page asks with `host.platform` and hears the answer on any
//! device, with no code of the app's between: also when the OS ended the
//! app while its gallery or picker was open, and when a gallery save
//! first needs the user's yes.

use crate::app::App;
use crate::{mime_type_of, ClipboardAct, PickedImage, PlatformAsk, SaveFailure, SavePlace, SavedImage};

use crate::android::{PlatformEvent, SaveResult};
use crate::device::{Device, DialogHost};
use crate::Program;
use crate::windows::WindowId;

/// An answer the device kept on disk until the app takes it
/// (`Device::pending_completion`), as the device would send it.
#[derive(Clone, Debug, PartialEq)]
enum KeptAnswer {
    /// `SAVE`: result, path, error.
    Save { result: SaveResult, path: String, error: String },
    /// `SELECT` or `CAMERA`: the photo's path ("" none), its rotation.
    Photo { path: String, exif_degrees: u32 },
}

impl KeptAnswer {
    /// The answer a device's kept lines hold.
    ///
    /// Returns `None` for no answer, and for lines no device writes.
    fn parse(kept: &str) -> Option<KeptAnswer> {
        let lines: Vec<&str> = kept.split('\n').collect();
        match (lines.first().copied(), lines.len()) {
            (Some("SAVE"), n) if n >= 4 => {
                let result: SaveResult = match lines[1].trim() {
                    "0" => SaveResult::Ok,
                    "1" => SaveResult::Canceled,
                    _ => SaveResult::Failed,
                };
                Some(KeptAnswer::Save { result, path: lines[2].to_string(), error: lines[3].to_string() })
            }
            // A fourth line (the pick's purpose, from an older app) is
            // not read: the answer goes to the page that waits.
            (Some("SELECT" | "CAMERA"), n) if n >= 3 => Some(KeptAnswer::Photo { path: lines[1].to_string(), exif_degrees: lines[2].trim().parse().unwrap_or(0) }),
            _ => None,
        }
    }

    /// The same answer as an event of the device.
    ///
    /// Returns `None` for an event that is no answer.
    fn of_event(event: &PlatformEvent) -> Option<KeptAnswer> {
        match event {
            PlatformEvent::SaveImageCompleted { result, path, error } => Some(KeptAnswer::Save { result: *result, path: path.clone(), error: error.clone() }),
            PlatformEvent::SelectImageCompleted { path, exif_degrees } | PlatformEvent::CaptureCameraCompleted { path, exif_degrees } => Some(KeptAnswer::Photo { path: path.clone(), exif_degrees: *exif_degrees }),
            _ => None,
        }
    }
}

/// A gallery save that waits for the user's yes to save (Android 9 and
/// older).
struct SaveWaitingForYes {
    /// The permission asked, by its OS name.
    permission: &'static str,
    file_name: String,
    album: String,
    bytes: Vec<u8>,
}

/// The asks on their way to the device, and the answers on their way
/// back.
#[derive(Default)]
pub(crate) struct DeviceAsks {
    /// A gallery save held until the user answers the permission's ask.
    save_waiting_for_yes: Option<SaveWaitingForYes>,
    /// The answer the device kept from before this run's loop listened,
    /// until `hand_kept_answer`.
    kept: Option<KeptAnswer>,
    /// A copy of that answer the device may still send as an event, before
    /// or after it is handed: dropped once, so the page hears it once.
    /// Forgotten at a page's next ask for an answer, which the copy cannot
    /// come after.
    kept_twin: Option<KeptAnswer>,
    /// What the pages asked of the window, oldest first, until the loop takes
    /// it. Grows at the first ask.
    window_asks: Vec<(WindowAsk, WindowId)>,
}

/// What a page asks of the window, which the loop does and not the device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WindowAsk {
    /// `PlatformAsk::Announce`: the window has the screen reader.
    Announce(String),
    /// `PlatformAsk::Clipboard`: the loop writes the text that has the keyboard.
    Clipboard(ClipboardAct),
    /// `PlatformAsk::CloseWindow`.
    Close,
    /// `PlatformAsk::AskToCloseWindow`.
    AskToClose,
    /// `PlatformAsk::MinimizeWindow`.
    Minimize,
    /// `PlatformAsk::MaximizeOrRestoreWindow`.
    MaximizeOrRestore,
}

impl DeviceAsks {
    /// Takes the answer the device kept (`Device::pending_completion`),
    /// to hand it with `hand_kept_answer` once the pages came back.
    pub(crate) fn read_kept_answer(&mut self, device: &dyn Device) {
        let kept: String = device.pending_completion();
        if kept.is_empty() {
            return;
        }
        self.kept = KeptAnswer::parse(&kept);
        self.kept_twin = self.kept.clone();
        if self.kept.is_none() {
            log::warn!("TURBODOT_PLATFORM kept answer not understood, dropped: {kept:?}");
            device.acknowledge_completion();
        }
    }

    /// Hands the answer the device kept to the page that waits for it,
    /// and tells the device it was taken.
    ///
    /// Needed after the OS ended the app while its gallery, camera or
    /// picker of a place was open: the page came back (`Program::restore_pages`)
    /// and waits again.
    pub(crate) fn hand_kept_answer<A: App>(&mut self, device: &dyn Device, program: &mut Program<A>) {
        let Some(kept) = self.kept.take() else { return };
        log::info!("TURBODOT_PLATFORM kept answer handed: {kept:?}");
        device.acknowledge_completion();
        hand(&kept, program);
    }

    /// Carries out every ask the program's pages made since the last
    /// call, oldest first. `dialog`: the loop's window and waker, for a
    /// dialog the device opens. An ask for a folder or a file that the
    /// device opens no dialog for is answered "none" here, at once.
    pub(crate) fn carry_out<A: App>(&mut self, device: &dyn Device, program: &mut Program<A>, dialog: &DialogHost<'_>) {
        while let Some((ask, window)) = program.take_platform_ask_of_window() {
            if matches!(ask, PlatformAsk::SelectImage | PlatformAsk::CaptureCamera | PlatformAsk::SaveImage { .. }) {
                self.kept_twin = None;
            }
            match ask {
                PlatformAsk::SelectImage => device.select_image(),
                PlatformAsk::PickFolder { title } => {
                    if !device.pick_folder(&title, dialog) {
                        log::info!("TURBODOT_PLATFORM pick_folder: no dialog on this device, answering none picked");
                        program.folder_picked(None);
                    }
                }
                PlatformAsk::PickFile { title, extensions } => {
                    if !device.pick_file(&title, &extensions, dialog) {
                        log::info!("TURBODOT_PLATFORM pick_file: no dialog on this device, answering none picked");
                        program.file_picked(None);
                    }
                }
                PlatformAsk::CaptureCamera => device.capture_camera(),
                PlatformAsk::SaveImage { file_name, bytes, place: SavePlace::Gallery { album } } => match device.save_permission() {
                    Some(permission) => {
                        log::info!("TURBODOT_PLATFORM save waits for the user's yes: {permission}");
                        device.request_permission(permission);
                        self.save_waiting_for_yes = Some(SaveWaitingForYes { permission, file_name, album, bytes });
                    }
                    None => device.save_image_to_gallery(&file_name, mime_type_of(&file_name), &album, &bytes),
                },
                PlatformAsk::SaveImage { file_name, bytes, place: SavePlace::UserChooses } => device.save_image_to_chosen_place(&file_name, mime_type_of(&file_name), &bytes),
                PlatformAsk::ShareImage { path, subject, body } => device.share_image(&path, mime_type_of(&path), &subject, &body),
                PlatformAsk::MailLog { to, subject, body } => device.mail_log(&to, &subject, &body),
                PlatformAsk::OpenUrl { url } => device.open_url(&url),
                PlatformAsk::Announce { words } => self.window_asks.push((WindowAsk::Announce(words), window)),
                PlatformAsk::CopyText { text } => device.clipboard_set(&text),
                PlatformAsk::Clipboard(act) => self.window_asks.push((WindowAsk::Clipboard(act), window)),
                PlatformAsk::PasteText => {
                    program.text_pasted(device.clipboard_get());
                }
                PlatformAsk::OpenStorePage { app_id } => device.open_store_page(&app_id),
                PlatformAsk::MoveToBackground => device.move_to_background(),
                PlatformAsk::CloseWindow | PlatformAsk::AskToCloseWindow | PlatformAsk::MinimizeWindow if cfg!(target_os = "android") => device.move_to_background(),
                PlatformAsk::CloseWindow => self.window_asks.push((WindowAsk::Close, window)),
                PlatformAsk::AskToCloseWindow => self.window_asks.push((WindowAsk::AskToClose, window)),
                PlatformAsk::MinimizeWindow => self.window_asks.push((WindowAsk::Minimize, window)),
                PlatformAsk::MaximizeOrRestoreWindow => self.window_asks.push((WindowAsk::MaximizeOrRestore, window)),
                PlatformAsk::LockOrientation { is_locked } => device.lock_orientation(is_locked),
                PlatformAsk::SetRotationCrossfade { is_on } => device.set_rotation_crossfade(is_on),
            }
        }
    }

    /// The oldest thing a page asked of a window that the loop has not taken,
    /// and which window: the asking page's.
    ///
    /// Needed because the loop has the windows, not the device.
    pub(crate) fn take_window_ask(&mut self) -> Option<(WindowAsk, WindowId)> {
        (!self.window_asks.is_empty()).then(|| self.window_asks.remove(0))
    }

    /// Hands the device's answers among `events` to the pages that wait
    /// for them, and goes on with a save the user said yes to.
    pub(crate) fn hand_answers<A: App>(&mut self, device: &dyn Device, program: &mut Program<A>, events: &[PlatformEvent]) {
        for event in events {
            if let PlatformEvent::PermissionResult { permission, granted } = event {
                if let Some(save) = self.save_waiting_for_yes.take_if(|save| save.permission == permission.as_str()) {
                    if *granted {
                        device.save_image_to_gallery(&save.file_name, mime_type_of(&save.file_name), &save.album, &save.bytes);
                    } else if !program.image_saved(Err(SaveFailure::NoPermission)) {
                        log::info!("TURBODOT_PLATFORM save not allowed, and no page waits for it");
                    }
                }
                continue;
            }
            // A dialog's answer is never kept by the device: it goes
            // straight to the page.
            if let PlatformEvent::FolderPicked { path } | PlatformEvent::FilePicked { path } = event {
                let is_heard: bool = if matches!(event, PlatformEvent::FolderPicked { .. }) { program.folder_picked(path.clone()) } else { program.file_picked(path.clone()) };
                if !is_heard {
                    log::info!("TURBODOT_PLATFORM answer with no page waiting for it, dropped: {event:?}");
                }
                continue;
            }
            let Some(answer) = KeptAnswer::of_event(event) else { continue };
            // The device kept this answer and sends it too: the page heard
            // it from the kept one, or hears it from there.
            if self.kept_twin.as_ref() == Some(&answer) {
                self.kept_twin = None;
                log::info!("TURBODOT_PLATFORM kept answer sent again, dropped: {answer:?}");
                continue;
            }
            device.acknowledge_completion();
            hand(&answer, program);
        }
    }
}

/// Hands `answer` to the page that waits for it; logs it when none does.
fn hand<A: App>(answer: &KeptAnswer, program: &mut Program<A>) {
    let is_heard: bool = match answer {
        KeptAnswer::Save { result, path, error } => program.image_saved(match result {
            SaveResult::Ok => Ok(SavedImage { path: path.clone() }),
            SaveResult::Canceled => Err(SaveFailure::Canceled),
            SaveResult::Failed => Err(SaveFailure::Failed { error: error.clone() }),
        }),
        KeptAnswer::Photo { path, exif_degrees } => program.image_picked((!path.is_empty()).then(|| PickedImage { path: path.into(), rotation_degrees: *exif_degrees })),
    };
    if !is_heard {
        log::info!("TURBODOT_PLATFORM answer with no page waiting for it, dropped: {answer:?}");
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::*;

    /// A device that notes each call, keeps an answer as given, and wants
    /// a permission to save when told to.
    #[derive(Default)]
    struct NotingDevice {
        calls: Mutex<Vec<String>>,
        kept: Mutex<String>,
        save_permission: Option<&'static str>,
        /// Whether it opens a dialog for a folder or a file.
        has_dialogs: bool,
    }

    impl NotingDevice {
        fn note(&self, call: String) {
            self.calls.lock().unwrap().push(call);
        }

        fn calls(&self) -> Vec<String> {
            std::mem::take(&mut *self.calls.lock().unwrap())
        }
    }

    impl crate::DeviceFacts for NotingDevice {
        fn local_date(&self) -> crate::LocalDate {
            crate::LocalDate { year: 2026, month: 12, day: 6 }
        }
    }

    impl Device for NotingDevice {
        fn name(&self) -> &'static str {
            "noting"
        }
        fn data_dir(&self) -> PathBuf {
            PathBuf::new()
        }
        fn select_image(&self) {
            self.note("select_image".to_string());
        }
        fn capture_camera(&self) {
            self.note("capture_camera".to_string());
        }
        fn save_permission(&self) -> Option<&'static str> {
            self.save_permission
        }
        fn pick_folder(&self, title: &str, _dialog: &DialogHost<'_>) -> bool {
            self.note(format!("pick_folder {title}"));
            self.has_dialogs
        }
        fn pick_file(&self, title: &str, extensions: &[String], _dialog: &DialogHost<'_>) -> bool {
            self.note(format!("pick_file {title} {extensions:?}"));
            self.has_dialogs
        }
        fn request_permission(&self, permission: &str) {
            self.note(format!("request_permission {permission}"));
        }
        fn save_image_to_gallery(&self, file_name: &str, mime_type: &str, album: &str, bytes: &[u8]) {
            self.note(format!("save_image_to_gallery {file_name} {mime_type} {album} {bytes:?}"));
        }
        fn save_image_to_chosen_place(&self, file_name: &str, mime_type: &str, bytes: &[u8]) {
            self.note(format!("save_image_to_chosen_place {file_name} {mime_type} {bytes:?}"));
        }
        fn share_image(&self, path: &str, mime_type: &str, subject: &str, body: &str) {
            self.note(format!("share_image {path} {mime_type} {subject} {body}"));
        }
        fn mail_log(&self, to: &str, subject: &str, body: &str) {
            self.note(format!("mail_log {to} {subject} {body}"));
        }
        fn open_url(&self, url: &str) {
            self.note(format!("open_url {url}"));
        }
        fn open_store_page(&self, app_id: &str) {
            self.note(format!("open_store_page {app_id}"));
        }
        fn move_to_background(&self) {
            self.note("move_to_background".to_string());
        }
        fn lock_orientation(&self, is_locked: bool) {
            self.note(format!("lock_orientation {is_locked}"));
        }
        fn set_rotation_crossfade(&self, is_on: bool) {
            self.note(format!("set_rotation_crossfade {is_on}"));
        }
        fn pending_completion(&self) -> String {
            self.kept.lock().unwrap().clone()
        }
        fn acknowledge_completion(&self) {
            self.kept.lock().unwrap().clear();
            self.note("acknowledge_completion".to_string());
        }
    }

    /// The loop's test page as a program's only page.
    fn program() -> Program<()> {
        crate::start::tests::test_program()
    }

    /// Asks the device through the test page's host, as a page does.
    fn ask(program: &mut Program<()>, asks: impl FnOnce(&mut crate::Platform<'_>)) {
        program.with_page::<crate::FileOnlyPage>(|_, host| asks(&mut host.platform));
    }

    /// Every ask reaches the device in its words, a save's and a share's
    /// type from the file's name.
    #[test]
    fn every_ask_reaches_the_device() {
        let device: NotingDevice = NotingDevice { has_dialogs: true, ..NotingDevice::default() };
        let mut program: Program<()> = program();
        let mut asks: DeviceAsks = DeviceAsks::default();
        ask(&mut program, |platform| {
            platform.select_image();
            platform.pick_folder("Open a project");
            platform.pick_file("Open a note", &["md", "txt"]);
            platform.capture_camera();
            platform.save_image("a.jpg", vec![1], SavePlace::Gallery { album: "Album".to_string() });
            platform.save_image("b.png", vec![2], SavePlace::UserChooses);
            platform.share_image("c.webp", "subject", "body");
            platform.mail_log("help@example.com", "subject", "body");
            platform.open_url("https://example.com/");
            platform.open_store_page("com.example.game");
            platform.move_to_background();
            platform.lock_orientation(true);
            platform.set_rotation_crossfade(true);
        });
        asks.carry_out(&device, &mut program, &DialogHost::NONE);
        assert_eq!(device.calls(), [
            "select_image",
            "pick_folder Open a project",
            "pick_file Open a note [\"md\", \"txt\"]",
            "capture_camera",
            "save_image_to_gallery a.jpg image/jpeg Album [1]",
            "save_image_to_chosen_place b.png image/png [2]",
            "share_image c.webp image/webp subject body",
            "mail_log help@example.com subject body",
            "open_url https://example.com/",
            "open_store_page com.example.game",
            "move_to_background",
            "lock_orientation true",
            "set_rotation_crossfade true",
        ]);
        assert_eq!(program.take_platform_ask(), None, "each ask taken once");
    }

    /// A dialog's answer reaches the page that waits for it, a folder's
    /// and a file's each to its own; with no page waiting it is dropped.
    #[test]
    fn a_dialog_s_answer_reaches_the_page_that_asked() {
        let device: NotingDevice = NotingDevice { has_dialogs: true, ..NotingDevice::default() };
        let mut program: Program<()> = program();
        let mut asks: DeviceAsks = DeviceAsks::default();
        ask(&mut program, |platform| platform.pick_folder("Open a project"));
        asks.carry_out(&device, &mut program, &DialogHost::NONE);
        assert!(program.is_waiting_for_path(), "the dialog is open");
        asks.hand_answers(&device, &mut program, &[PlatformEvent::FilePicked { path: Some(PathBuf::from("a.md")) }]);
        assert!(program.is_waiting_for_path(), "a file's answer is not the folder's");
        asks.hand_answers(&device, &mut program, &[PlatformEvent::FolderPicked { path: Some(PathBuf::from("projects/game")) }]);
        assert!(!program.is_waiting_for_path(), "the page heard its folder");

        ask(&mut program, |platform| platform.pick_file("Open a note", &[]));
        asks.carry_out(&device, &mut program, &DialogHost::NONE);
        assert!(program.is_waiting_for_path());
        asks.hand_answers(&device, &mut program, &[PlatformEvent::FilePicked { path: None }]);
        assert!(!program.is_waiting_for_path(), "the page heard that none was picked");
        assert!(!program.file_picked(None), "no page waits: the answer is dropped");
    }

    /// The clipboard's text is asked for once, by the page that waits.
    #[test]
    fn a_paste_with_no_page_waiting_is_dropped() {
        assert!(!program().text_pasted(Some("a".to_string())), "no page asked");
    }

    /// A device with no dialog answers a folder's and a file's ask with
    /// none at once: no page waits for a dialog that never opens.
    #[test]
    fn an_ask_for_a_folder_on_a_device_with_no_dialog_is_answered_none_at_once() {
        let device: NotingDevice = NotingDevice::default();
        let mut program: Program<()> = program();
        let mut asks: DeviceAsks = DeviceAsks::default();
        ask(&mut program, |platform| {
            platform.pick_folder("Open a project");
            platform.pick_file("Open a note", &[]);
        });
        assert!(program.is_waiting_for_path());
        asks.carry_out(&device, &mut program, &DialogHost::NONE);
        assert_eq!(device.calls(), ["pick_folder Open a project", "pick_file Open a note []"]);
        assert!(!program.is_waiting_for_path(), "both answered");
    }

    /// A gallery save that needs the user's yes asks for it, and saves
    /// only after a yes; a no answers the page at once.
    #[test]
    fn a_save_that_needs_a_yes_waits_for_it() {
        let device: NotingDevice = NotingDevice { save_permission: Some("WRITE"), ..NotingDevice::default() };
        let mut program: Program<()> = program();
        let mut asks: DeviceAsks = DeviceAsks::default();
        ask(&mut program, |platform| platform.save_image("a.jpg", vec![7], SavePlace::Gallery { album: "Album".to_string() }));
        asks.carry_out(&device, &mut program, &DialogHost::NONE);
        assert_eq!(device.calls(), ["request_permission WRITE"], "no save before the yes");
        asks.hand_answers(&device, &mut program, &[PlatformEvent::PermissionResult { permission: "OTHER".to_string(), granted: true }]);
        assert_eq!(device.calls(), Vec::<String>::new(), "another permission's answer is not the save's");
        asks.hand_answers(&device, &mut program, &[PlatformEvent::PermissionResult { permission: "WRITE".to_string(), granted: true }]);
        assert_eq!(device.calls(), ["save_image_to_gallery a.jpg image/jpeg Album [7]"]);

        ask(&mut program, |platform| platform.save_image("b.jpg", vec![8], SavePlace::Gallery { album: "Album".to_string() }));
        asks.carry_out(&device, &mut program, &DialogHost::NONE);
        let _ = device.calls();
        assert!(program.is_waiting_for_answer());
        asks.hand_answers(&device, &mut program, &[PlatformEvent::PermissionResult { permission: "WRITE".to_string(), granted: false }]);
        assert_eq!(device.calls(), Vec::<String>::new(), "no save after a no");
        assert!(!program.is_waiting_for_answer(), "the page heard the no");
    }

    /// An answer the device kept from an ended run reaches the page that
    /// waits again, once, though the device also sends it as an event;
    /// a new answer after it is heard.
    #[test]
    fn a_kept_answer_reaches_the_page_once() {
        let device: NotingDevice = NotingDevice::default();
        *device.kept.lock().unwrap() = "SELECT\nphoto.jpg\n90".to_string();
        let mut program: Program<()> = program();
        let mut asks: DeviceAsks = DeviceAsks::default();
        asks.read_kept_answer(&device);
        // The page that came back waits again.
        ask(&mut program, |platform| platform.select_image());
        let _ = program.take_platform_ask();
        let event: PlatformEvent = PlatformEvent::SelectImageCompleted { path: "photo.jpg".to_string(), exif_degrees: 90 };
        asks.hand_answers(&device, &mut program, std::slice::from_ref(&event));
        assert!(program.is_waiting_for_image(), "the event of the kept answer is not handed before the kept one");
        asks.hand_kept_answer(&device, &mut program);
        assert!(!program.is_waiting_for_image(), "the kept answer handed");
        assert_eq!(device.calls(), ["acknowledge_completion"]);
        assert_eq!(device.pending_completion(), "");

        ask(&mut program, |platform| platform.select_image());
        let _ = program.take_platform_ask();
        asks.hand_answers(&device, &mut program, &[event]);
        assert!(!program.is_waiting_for_image(), "the same photo picked again is a new answer");
    }

    /// The device's copy of a kept answer that comes after it was handed
    /// is dropped; a copy that never comes is forgotten at the page's next
    /// ask, so the next same answer is heard.
    #[test]
    fn a_kept_answer_s_late_copy_is_dropped_and_a_missing_one_forgotten() {
        let save: PlatformEvent = PlatformEvent::SaveImageCompleted { result: SaveResult::Ok, path: "content://media/1".to_string(), error: String::new() };
        for is_copy_sent in [true, false] {
            let device: NotingDevice = NotingDevice::default();
            *device.kept.lock().unwrap() = "SAVE\n0\ncontent://media/1\n".to_string();
            let mut program: Program<()> = program();
            let mut asks: DeviceAsks = DeviceAsks::default();
            asks.read_kept_answer(&device);
            ask(&mut program, |platform| platform.save_image("a.png", vec![1], SavePlace::UserChooses));
            let _ = program.take_platform_ask();
            asks.hand_kept_answer(&device, &mut program);
            assert!(!program.is_waiting_for_answer(), "the kept answer handed");
            if is_copy_sent {
                ask(&mut program, |platform| platform.save_image("a.png", vec![1], SavePlace::UserChooses));
                let _ = program.take_platform_ask();
                asks.hand_answers(&device, &mut program, std::slice::from_ref(&save));
                assert!(program.is_waiting_for_answer(), "the late copy is dropped");
                asks.hand_answers(&device, &mut program, std::slice::from_ref(&save));
                assert!(!program.is_waiting_for_answer(), "a second same answer is heard");
            } else {
                ask(&mut program, |platform| platform.save_image("a.png", vec![1], SavePlace::UserChooses));
                asks.carry_out(&device, &mut program, &DialogHost::NONE);
                asks.hand_answers(&device, &mut program, std::slice::from_ref(&save));
                assert!(!program.is_waiting_for_answer(), "the answer to the new ask is heard");
            }
        }
    }

    #[test]
    fn kept_answers_read_as_the_device_writes_them() {
        assert_eq!(KeptAnswer::parse("SAVE\n0\ncontent://media/1\n"), Some(KeptAnswer::Save { result: SaveResult::Ok, path: "content://media/1".to_string(), error: String::new() }));
        assert_eq!(KeptAnswer::parse("SAVE\n2\n\ndisk full"), Some(KeptAnswer::Save { result: SaveResult::Failed, path: String::new(), error: "disk full".to_string() }));
        assert_eq!(KeptAnswer::parse("CAMERA\nshot.jpg\n270\nclone"), Some(KeptAnswer::Photo { path: "shot.jpg".to_string(), exif_degrees: 270 }));
        assert_eq!(KeptAnswer::parse("SELECT"), None);
        assert_eq!(KeptAnswer::parse("WHAT\n1\n2\n3"), None);
    }
}
