//! What a page asks of the device it runs on: a photo from the gallery,
//! a photo from the camera. The host carries an ask out
//! (`Program::take_platform_ask`) and hands the answer back
//! (`Program::image_picked`), to the page that asked.
//!
//! Needed so the page that asks is the page that gets the answer, with
//! no list of purposes in the program: on a phone the gallery covers
//! the program, which the OS may end meanwhile, and the answer then
//! reaches the page as it came back (`Program::restore_pages`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::pages::PageId;

/// One thing a page asked of the device, for the host to carry out:
/// what `Program::take_platform_ask` returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlatformAsk {
    /// Open the device's gallery: the user picks one photo, or none.
    SelectImage,
    /// Open the device's camera: the user takes one photo, or none.
    CaptureCamera,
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

/// What a page asks of the device: `host.platform`.
///
/// The page that asks gets the answer in `Page::image_picked`, also
/// when the OS ended the program while the gallery or the camera was
/// open and the page came back (`Program::restore_pages`).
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
        self.asks.ask(self.caller, PlatformAsk::SelectImage);
    }

    /// Opens the device's camera. The user takes one photo, or none:
    /// the page hears it in `Page::image_picked`.
    ///
    /// WARNING: as `select_image`.
    pub fn capture_camera(&mut self) {
        self.asks.ask(self.caller, PlatformAsk::CaptureCamera);
    }
}

/// The program's asks of the device: the ones the host has not taken
/// yet, and the page that waits for a photo.
#[derive(Default)]
pub(crate) struct PlatformAsks {
    /// Asks the host has not taken yet, oldest first. Grows at the first
    /// ask: a program that never asks allocates nothing.
    pub(crate) to_take: Vec<PlatformAsk>,
    /// Page that waits for a photo, and what it asked. A second ask
    /// takes the place of the first: the device shows one gallery or
    /// camera at a time.
    pub(crate) waiting: Option<(PageId, PlatformAsk)>,
    /// True from an ask until the program checked that the asking page
    /// can hear its answer (`Program::check_asking_page`).
    pub(crate) is_unchecked: bool,
}

impl PlatformAsks {
    fn ask(&mut self, page: PageId, ask: PlatformAsk) {
        self.to_take.push(ask);
        self.waiting = Some((page, ask));
        self.is_unchecked = true;
    }
}
