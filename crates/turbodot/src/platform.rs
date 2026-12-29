//! What a page asks of the device it runs on: a photo from the gallery or
//! the camera, a folder or a file from the device's dialog, a picture
//! saved or shared, a mail, a link, the store page, the app sent to the
//! background, the screen's turning, the clipboard. The host carries an
//! ask out (`Program::take_platform_ask`) and hands an answer back
//! (`Program::image_picked`, `Program::image_saved`,
//! `Program::folder_picked`, `Program::file_picked`,
//! `Program::text_pasted`) to the page that asked.
//!
//! Needed so the page that asks is the page that gets the answer, with
//! no list of purposes in the program: on a phone the gallery covers
//! the program, which the OS may end meanwhile, and the answer then
//! reaches the page as it came back (`Program::restore_pages`). And so a
//! page reaches no OS itself: a test answers its asks with no device.

use std::path::PathBuf;

use crate::pages::PageId;

/// Whether `address` is a web page's (`https://`, `http://`) or a mail's
/// (`mailto:`), the case of its start not counted: the addresses TurboDot
/// opens by itself when a link is pressed.
///
/// Needed because a link may come from a text the program did not write,
/// such as a Markdown file a user opens, and the OS runs what some other
/// addresses name: `file:///C:/tools/setup.exe` starts that program. A
/// handler that knows an address is safe opens it itself
/// (`Platform::open_url`).
pub fn is_web_or_mail(address: &str) -> bool {
    ["https://", "http://", "mailto:"].iter().any(|start| address.get(..start.len()).is_some_and(|begins| begins.eq_ignore_ascii_case(start)))
}

/// What the keyboard's Ctrl+X, Ctrl+C and Ctrl+V do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardAct {
    Cut,
    Copy,
    Paste,
}

/// One thing a page asked of the device, for the host to carry out:
/// what `Program::take_platform_ask` returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlatformAsk {
    /// Open the device's gallery: the user picks one photo, or none.
    /// Answered by `Program::image_picked`.
    SelectImage,
    /// Open the device's camera: the user takes one photo, or none.
    /// Answered by `Program::image_picked`.
    CaptureCamera,
    /// Open the device's dialog for a folder: the user picks one, or
    /// none. Answered by `Program::folder_picked`.
    PickFolder {
        /// The dialog's title.
        title: String,
    },
    /// Open the device's dialog for a file: the user picks one, or none.
    /// Answered by `Program::file_picked`.
    PickFile {
        /// The dialog's title.
        title: String,
        /// The extensions of the files the dialog shows, with no dot
        /// (`md`, `png`). Empty: every file.
        extensions: Vec<String>,
    },
    /// Save a picture's file. Answered by `Program::image_saved`.
    SaveImage {
        /// The file's name with its extension (`FP_2026-12-04-3.jpg`):
        /// the extension says the picture's type.
        file_name: String,
        /// The file's bytes, encoded.
        bytes: Vec<u8>,
        /// Where the file goes.
        place: SavePlace,
    },
    /// Open the device's share sheet for a picture's file.
    ShareImage {
        /// The file: a path, or a `content://` address a save answered.
        path: String,
        /// The share's subject, where the app shared to has one (a mail).
        subject: String,
        /// The share's text.
        body: String,
    },
    /// Open a mail to `to` with the app's log attached; where the device
    /// cannot attach a log, a plain mail.
    MailLog {
        /// Address the mail goes to.
        to: String,
        /// The mail's subject.
        subject: String,
        /// The mail's text.
        body: String,
    },
    /// Open `url` in what the device opens it with: a browser for
    /// `https:`, the mail app for `mailto:`.
    OpenUrl {
        /// The address.
        url: String,
    },
    /// Have the screen reader say `words`, when one is on.
    Announce {
        /// The words, as they are said.
        words: String,
    },
    /// Put `text` on the device's clipboard.
    CopyText {
        /// The text, as it is pasted.
        text: String,
    },
    /// Hand over the text on the device's clipboard. Answered by
    /// `Program::text_pasted`.
    PasteText,
    /// Do what the keyboard's Ctrl+X, Ctrl+C or Ctrl+V does, for the text that
    /// has the keyboard.
    Clipboard(ClipboardAct),
    /// Open an app's page in the device's store: on Android, Google Play's
    /// page of the app whose id is `app_id`, in the store's app where
    /// there is one, else on the web.
    OpenStorePage {
        /// The app's id in the store (`com.example.game`).
        app_id: String,
    },
    /// Send the app to the background, as the device's home key does.
    MoveToBackground,
    /// Close the window, and end the program with it. A phone, which has no
    /// window to close, sends the app to the background.
    CloseWindow,
    /// Do what the window's X does: ask every page, and close the window when
    /// none says no. A phone sends the app to the background.
    AskToCloseWindow,
    /// Put the window away, into the taskbar. A phone sends the app to the
    /// background.
    MinimizeWindow,
    /// Make the window as large as its screen, or give it back the size it
    /// had. Nothing on a phone.
    MaximizeOrRestoreWindow,
    /// Hold the screen in the rotation it shows now (`is_locked`), or let
    /// it turn with the device again.
    LockOrientation {
        /// True holds the screen; false lets it turn.
        is_locked: bool,
    },
    /// Turn the screen with a crossfade in place of the device's turning
    /// animation (`is_on`), or with the device's own again.
    SetRotationCrossfade {
        /// True crossfades; false is the device's own animation.
        is_on: bool,
    },
}

/// Where a saved picture goes: `Platform::save_image`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavePlace {
    /// The device's gallery, in the album `album` (Android: the folder
    /// `Pictures/<album>`).
    Gallery {
        /// The album's name, as the gallery shows it.
        album: String,
    },
    /// A place the user picks in the device's own picker (Android: the
    /// document picker; a PC stand-in picks a folder of its own).
    UserChooses,
}

/// A photo the user picked or took: what `Page::image_picked` gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickedImage {
    /// The program's own copy of the photo: it stays readable after the
    /// gallery's grant ends, and after the OS ended the program.
    pub path: PathBuf,
    /// How far the photo is turned in its file, clockwise, in degrees:
    /// 0, 90, 180 or 270, from its EXIF. 0 where the device says
    /// nothing.
    pub rotation_degrees: u32,
}

/// A saved picture: what `Page::image_saved` gets when the save worked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedImage {
    /// Where the file is: a path, or on Android a `content://` address
    /// (the gallery and the document picker give no path). A share takes
    /// it as it is (`Platform::share_image`).
    pub path: String,
}

/// Why a picture was not saved: what `Page::image_saved` gets when the
/// save did not work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveFailure {
    /// The user closed the device's picker of a place (`SavePlace::UserChooses`)
    /// without picking one.
    Canceled,
    /// The user did not let the app save to the gallery (Android 9 and
    /// older ask for it).
    NoPermission,
    /// The device could not write the file: `error` is its reason, in its
    /// own words.
    Failed {
        /// The device's reason.
        error: String,
    },
}

/// A photo another app shared into this one ("share", "open with"): what
/// the app's start hears, since no page asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedImage {
    /// The program's own copy of the photo.
    Ready(PickedImage),
    /// The app that shared it did not let this one read it.
    Unreadable,
}

/// The type a file's name says it holds, by its extension: what a save
/// and a share tell the device. PNG for any other name.
pub fn mime_type_of(file_name: &str) -> &'static str {
    let extension: String = file_name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "image/png",
    }
}

/// What a page asks of the device: `host.platform`.
///
/// The page that asks for a photo or a save gets the answer in
/// `Page::image_picked` or `Page::image_saved`, also when the OS ended
/// the program while the gallery, the camera or the device's picker was
/// open and the page came back (`Program::restore_pages`). The page that
/// asks for a folder or a file gets the answer in `Page::folder_picked`
/// or `Page::file_picked`, and one that asks for the clipboard's text in
/// `Page::text_pasted`. The other asks have no answer.
pub struct Platform<'a> {
    pub(crate) asks: &'a mut PlatformAsks,
    /// Page whose function is running: the page that asks.
    pub(crate) caller: PageId,
}

impl Platform<'_> {
    /// Opens the device's gallery. The user picks one photo, or none:
    /// the page hears it in `Page::image_picked`.
    ///
    /// WARNING: a debug build stops when the page cannot hear the
    /// answer: it has no `Page::image_picked`, or (in a program that
    /// lists pages that come back) it does not come back after the OS
    /// ended the program (`Program::restorable`).
    pub fn select_image(&mut self) {
        self.asks.ask(PlatformAsk::SelectImage);
        self.asks.waiting_photo = Some(self.caller);
    }

    /// Opens the device's camera. The user takes one photo, or none:
    /// the page hears it in `Page::image_picked`.
    ///
    /// WARNING: as `select_image`.
    pub fn capture_camera(&mut self) {
        self.asks.ask(PlatformAsk::CaptureCamera);
        self.asks.waiting_photo = Some(self.caller);
    }

    /// Opens the device's dialog for a folder, titled `title`. The user
    /// picks one, or none: the page hears it in `Page::folder_picked`.
    /// The dialog lets the user make a new folder and pick it.
    ///
    /// Needed by a page that opens or makes a project. The window goes
    /// on drawing while the dialog is open: the page hears the answer in
    /// a later frame.
    ///
    /// Gotcha: a device with no such dialog answers none at once: a
    /// build without the cargo feature `dialogs`, and Android. The ask
    /// is not kept when the OS ends the program meanwhile.
    ///
    /// WARNING: a debug build stops when the page has no
    /// `Page::folder_picked`.
    pub fn pick_folder(&mut self, title: &str) {
        self.asks.ask(PlatformAsk::PickFolder { title: title.to_string() });
        self.asks.waiting_folder = Some(self.caller);
    }

    /// Opens the device's dialog for a file, titled `title`, showing
    /// the files whose extension is one of `extensions` (`["md",
    /// "txt"]`, no dot; empty: every file). The user picks one, or
    /// none: the page hears it in `Page::file_picked`.
    ///
    /// Gotcha: as `pick_folder`.
    ///
    /// WARNING: a debug build stops when the page has no
    /// `Page::file_picked`.
    pub fn pick_file(&mut self, title: &str, extensions: &[&str]) {
        self.asks.ask(PlatformAsk::PickFile { title: title.to_string(), extensions: extensions.iter().map(|extension| extension.to_string()).collect() });
        self.asks.waiting_file = Some(self.caller);
    }

    /// Saves a picture's file (`bytes`, encoded) as `file_name` in
    /// `place`: the page hears how it went in `Page::image_saved`.
    ///
    /// Needed by a page that saves the user's picture. Where the device
    /// wants the user's yes to save (Android 9 and older, the gallery),
    /// the save asks for it itself: the page hears one answer either way
    /// (`SaveFailure::NoPermission`).
    ///
    /// WARNING: as `select_image`, with `Page::image_saved`.
    pub fn save_image(&mut self, file_name: &str, bytes: Vec<u8>, place: SavePlace) {
        self.asks.ask(PlatformAsk::SaveImage { file_name: file_name.to_string(), bytes, place });
        self.asks.waiting_save = Some(self.caller);
    }

    /// Opens the device's share sheet for a picture's file (`path`, as a
    /// save answered it, or a file's path), with a subject and a text.
    /// No answer: the device cannot tell when the sheet closes.
    pub fn share_image(&mut self, path: &str, subject: &str, body: &str) {
        self.asks.ask(PlatformAsk::ShareImage { path: path.to_string(), subject: subject.to_string(), body: body.to_string() });
    }

    /// Opens a mail to `to` with the app's log attached, for a problem
    /// report; where the device cannot attach a log, a plain mail.
    pub fn mail_log(&mut self, to: &str, subject: &str, body: &str) {
        self.asks.ask(PlatformAsk::MailLog { to: to.to_string(), subject: subject.to_string(), body: body.to_string() });
    }

    /// Opens `url` in what the device opens it with: a browser for
    /// `https:`, the mail app for `mailto:`. Any address, where a pressed
    /// link opens web pages and mails alone (`is_web_or_mail`): the code
    /// that calls it chose the address.
    pub fn open_url(&mut self, url: &str) {
        self.asks.ask(PlatformAsk::OpenUrl { url: url.to_string() });
    }

    /// Has the screen reader say `words`, after what it is saying. Nothing
    /// happens when none is on.
    ///
    /// Needed for what comes while the person is somewhere else on the page,
    /// such as the answer in a chat: a reader says what the keyboard is on, and
    /// nothing of what changed elsewhere.
    pub fn announce(&mut self, words: &str) {
        self.asks.ask(PlatformAsk::Announce { words: words.to_string() });
    }

    /// Puts `text` on the device's clipboard, as a text field's Ctrl+C
    /// does with its selection.
    ///
    /// Needed by a page that copies what it shows in no text field: a
    /// file's path beside a "Copy" button.
    pub fn copy_text(&mut self, text: &str) {
        self.asks.ask(PlatformAsk::CopyText { text: text.to_string() });
    }

    /// Asks for the text on the device's clipboard: the page hears it in
    /// `Page::text_pasted`, before the next frame.
    ///
    /// Needed by a page that takes a paste with no text field: a terminal,
    /// whose `Surface` hears Ctrl+V as any key (`on:key=`). A field takes
    /// its paste itself.
    ///
    /// WARNING: a debug build stops when the page has no
    /// `Page::text_pasted`.
    pub fn paste_text(&mut self) {
        self.asks.ask(PlatformAsk::PasteText);
        self.asks.waiting_text = Some(self.caller);
    }

    /// Cuts, copies or pastes in the text that has the keyboard, as its keys
    /// do: a paste brings pictures and files too (`Page::picture_pasted`,
    /// `Page::files_given`).
    ///
    /// Needed by a right-click menu in a text (`Menu`), whose items say what
    /// Ctrl+X, Ctrl+C and Ctrl+V do.
    pub fn clipboard(&mut self, act: ClipboardAct) {
        self.asks.ask(PlatformAsk::Clipboard(act));
    }

    /// Opens the store's page of the app whose id is `app_id`: where the
    /// user rates it.
    pub fn open_store_page(&mut self, app_id: &str) {
        self.asks.ask(PlatformAsk::OpenStorePage { app_id: app_id.to_string() });
    }

    /// Sends the app to the background, as the device's home key does.
    pub fn move_to_background(&mut self) {
        self.asks.ask(PlatformAsk::MoveToBackground);
    }

    /// Closes the window, and the program ends with it: what its X does,
    /// with no page asked (`Page::may_close`). Every page and the program's
    /// state hear `quitting`. On a phone the app goes to the background.
    ///
    /// Needed by a page that kept the window open to ask first, once the
    /// answer is yes, and by a button that says "Quit".
    pub fn close_window(&mut self) {
        self.asks.ask_of_window(self.caller, PlatformAsk::CloseWindow);
    }

    /// Does what the window's X does: every page is asked (`Page::may_close`),
    /// and the window closes when none says no. On a phone the app goes to the
    /// background.
    ///
    /// Needed by code that closes the window as its X does: a menu's "Exit",
    /// a key of the program's own. A title bar's button does it with no code
    /// (`WindowButton action=close`).
    pub fn ask_to_close_window(&mut self) {
        self.asks.ask_of_window(self.caller, PlatformAsk::AskToCloseWindow);
    }

    /// Puts the window away, into the taskbar. On a phone the app goes to the
    /// background.
    ///
    /// Needed by code that does it: a key of the program's own. A title bar's
    /// button does it with no code (`WindowButton action=minimize`).
    pub fn minimize_window(&mut self) {
        self.asks.ask_of_window(self.caller, PlatformAsk::MinimizeWindow);
    }

    /// Makes the window as large as its screen, or gives it back the size it
    /// had (`DeviceRef::is_window_maximized` says which). Nothing on a phone.
    ///
    /// Needed by code that does it: a key of the program's own. A title bar's
    /// button does it with no code (`WindowButton action=maximize`).
    pub fn maximize_or_restore_window(&mut self) {
        self.asks.ask_of_window(self.caller, PlatformAsk::MaximizeOrRestoreWindow);
    }

    /// Holds the screen in the rotation it shows now (`is_locked`), or
    /// lets it turn with the device again.
    ///
    /// Needed while a finger works on something that must not turn under
    /// it (a stroke, a pinch).
    pub fn lock_orientation(&mut self, is_locked: bool) {
        self.asks.ask(PlatformAsk::LockOrientation { is_locked });
    }

    /// Turns the screen with a crossfade (`is_on`) in place of the
    /// device's turning animation, or with the device's own again.
    ///
    /// Needed when the picture stays put on the device as it turns: the
    /// device's animation would swing it round.
    pub fn set_rotation_crossfade(&mut self, is_on: bool) {
        self.asks.ask(PlatformAsk::SetRotationCrossfade { is_on });
    }
}

/// The program's asks of the device: the ones the host has not taken
/// yet, and the pages that wait for an answer.
#[derive(Default)]
pub(crate) struct PlatformAsks {
    /// Asks the host has not taken yet, oldest first. Grows at the first
    /// ask: a program that never asks allocates nothing.
    pub(crate) to_take: Vec<PlatformAsk>,
    /// For each ask in `to_take` that is about a window: its place there, and
    /// the page that asked. Empty unless such an ask waits.
    window_askers: Vec<(usize, PageId)>,
    /// Page that waits for a photo. A second ask takes the place of the
    /// first: the device shows one gallery or camera at a time.
    pub(crate) waiting_photo: Option<PageId>,
    /// Page that waits for a save's answer. A second save takes the place
    /// of the first.
    pub(crate) waiting_save: Option<PageId>,
    /// Page that waits for a folder. A second ask takes the place of the
    /// first: the device shows one dialog at a time.
    pub(crate) waiting_folder: Option<PageId>,
    /// Page that waits for a file. As `waiting_folder`.
    pub(crate) waiting_file: Option<PageId>,
    /// Page that waits for the clipboard's text.
    pub(crate) waiting_text: Option<PageId>,
    /// True from an ask until the program checked that the asking page
    /// can hear its answer (`Program::check_asking_page`).
    pub(crate) is_unchecked: bool,
}

impl PlatformAsks {
    pub(crate) fn ask(&mut self, ask: PlatformAsk) {
        self.to_take.push(ask);
        self.is_unchecked = true;
    }

    /// An ask about the window page `asker` is in: to close it, to minimize it.
    ///
    /// Needed because a program may have more than one window, and a page's
    /// ask means its own.
    pub(crate) fn ask_of_window(&mut self, asker: PageId, ask: PlatformAsk) {
        self.window_askers.push((self.to_take.len(), asker));
        self.ask(ask);
    }

    /// Takes the oldest ask, with the page that asked it of its window
    /// (`ask_of_window`); `PageId::NONE` for any other ask.
    pub(crate) fn take(&mut self) -> Option<(PlatformAsk, PageId)> {
        if self.to_take.is_empty() {
            return None;
        }
        let ask: PlatformAsk = self.to_take.remove(0);
        let mut asker: PageId = PageId::NONE;
        // Each place is of an ask still to take: one less from here on.
        self.window_askers.retain_mut(|(place, page)| {
            if *place == 0 {
                asker = *page;
                return false;
            }
            *place -= 1;
            true
        });
        Some((ask, asker))
    }

    /// Forgets a page that is gone: an answer for it must not reach a
    /// page made later with its id.
    pub(crate) fn forget(&mut self, page: PageId) {
        if self.waiting_photo == Some(page) {
            self.waiting_photo = None;
        }
        if self.waiting_save == Some(page) {
            self.waiting_save = None;
        }
        if self.waiting_folder == Some(page) {
            self.waiting_folder = None;
        }
        if self.waiting_file == Some(page) {
            self.waiting_file = None;
        }
        if self.waiting_text == Some(page) {
            self.waiting_text = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_names_its_type_by_its_extension() {
        assert_eq!(mime_type_of("FP_2026-12-04-3.jpg"), "image/jpeg");
        assert_eq!(mime_type_of("a.JPEG"), "image/jpeg");
        assert_eq!(mime_type_of("a.webp"), "image/webp");
        assert_eq!(mime_type_of("a.png"), "image/png");
        assert_eq!(mime_type_of("no extension"), "image/png");
    }

    /// A pressed link opens web pages and mails by itself, whatever the
    /// case of their start, and no other address.
    ///
    /// Red when a `file:` address, which the OS would run, opens.
    #[test]
    fn only_web_pages_and_mails_open_by_themselves() {
        for address in ["https://example.com", "HTTP://example.com", "mailto:a@example.com"] {
            assert!(is_web_or_mail(address), "{address}");
        }
        for address in ["file:///C:/tool.exe", "C:/tool.exe", "javascript:x", "tel:123", "http:/x", "", "docs/a.md", "é"] {
            assert!(!is_web_or_mail(address), "{address}");
        }
    }
}
