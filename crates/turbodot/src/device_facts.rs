//! Facts of the device a program runs on, as a page reads them
//! (`host.device`): today's date, device's language, its memory, its OS,
//! whether its screen takes fingers.
//!
//! Needed apart from the loop's device (`device::Device`: these facts and
//! the OS's calls) so pages built with no window read them too, and a
//! test hands a program fixed ones (`FixedDeviceFacts`).

use std::sync::Arc;

use crate::screen::{EdgesEpx, Screen, SizeEpx};

/// A day of the calendar (`DeviceFacts::local_date`): `month` 1 to 12,
/// `day` 1 to 31.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDate {
    pub year: i16,
    pub month: i8,
    pub day: i8,
}

/// Operating system a program runs on (`DeviceFacts::os`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Android,
    Ios,
    Linux,
    MacOs,
    Windows,
    /// One with no name here.
    Other,
}

impl Os {
    /// OS this build is for.
    pub const fn current() -> Os {
        if cfg!(target_os = "android") {
            Os::Android
        } else if cfg!(target_os = "ios") {
            Os::Ios
        } else if cfg!(target_os = "linux") {
            Os::Linux
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Other
        }
    }
}

/// What a page reads of the device: `host.device`.
///
/// Needed so a page reads a fact where it uses it (date of a save's
/// suggested name, read as the save screen opens), with no copy kept in
/// the program's state that some code must keep fresh.
///
/// Facts only: each call answers at once and changes nothing. What a
/// page asks of the device (a photo, a save) is `host.platform`.
pub trait DeviceFacts: Send + Sync {
    /// Today's date where the device is (its time zone).
    ///
    /// Needed on the device so a check can fix the day: a name made from
    /// the date (a save's suggested name) is then the same every run.
    fn local_date(&self) -> LocalDate;

    /// Device's memory in MB.
    ///
    /// Returns `None` when the OS does not say.
    fn system_memory_mb(&self) -> Option<u32> {
        None
    }

    /// Device's language as a lowercase id (`de`, `pt-br`).
    ///
    /// Returns `None` for English, and on the PC on purpose: a PC run and
    /// its shots look the same whatever the machine's language.
    fn system_language(&self) -> Option<String> {
        None
    }

    /// OS the program runs on. A test's device may name another, to try
    /// on a PC what a page shows on a phone.
    fn os(&self) -> Os {
        Os::current()
    }

    /// Whether the screen takes fingers: finger input, dp-based epx, the
    /// orientation read each frame.
    fn is_touch_device(&self) -> bool {
        false
    }
}

/// Facts that are plain values: device of a program with no loop, until
/// `Program::set_device`.
///
/// Needed by a test of a page that reads the device: it sets the day,
/// the language or the OS the page is to see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedDeviceFacts {
    pub local_date: LocalDate,
    pub system_memory_mb: Option<u32>,
    pub system_language: Option<String>,
    pub os: Os,
    pub is_touch_device: bool,
}

impl FixedDeviceFacts {
    /// 1970-01-01, no memory size, no language (English), the build's
    /// OS, no fingers: the same every run.
    pub const DEFAULT: FixedDeviceFacts = FixedDeviceFacts { local_date: LocalDate { year: 1970, month: 1, day: 1 }, system_memory_mb: None, system_language: None, os: Os::current(), is_touch_device: false };
}

/// Facts of a program no device was handed to. Static, so making a
/// program allocates nothing for them.
pub(crate) static NO_DEVICE: FixedDeviceFacts = FixedDeviceFacts::DEFAULT;

/// Device's facts as a page's host holds them: `host.device`. Reads as
/// `&dyn DeviceFacts` does: `host.device.local_date()`.
///
/// Needed so a call into a page costs one pointer for the device: which
/// device answers is looked up at a read, and most calls read none. Same
/// pointer leads to program's screen and clock (`Host::screen`,
/// `Host::now_secs`), so those cost a call into a page nothing.
#[derive(Clone, Copy)]
pub struct DeviceRef<'a> {
    pub(crate) facts: &'a ProgramFacts,
}

/// What a call into a page or into program's state reads of the program
/// itself: its device (`host.device`), its screen and its clock
/// (`Host::screen`, `Host::now_secs`, same on `AppHost`).
///
/// Needed as one struct program keeps: a host holds one pointer to it,
/// so a call into a page costs the same however much a host can read.
pub(crate) struct ProgramFacts {
    /// Program's device: the loop's, or one a test handed over
    /// (`Program::set_device`). `None`: fixed facts (`NO_DEVICE`).
    pub(crate) device: Option<Arc<dyn DeviceFacts>>,
    /// Screen pages are laid out against (`Program::set_screen`), or
    /// one made of the frame's size (`Screen::of_view`).
    pub(crate) screen: Screen,
    /// Safe edges pages are laid out against: `screen.notch_epx`, bottom
    /// raised over system bars and a risen keyboard.
    pub(crate) safe: EdgesEpx,
    /// Program's clock, in seconds (`Program::now_secs`).
    pub(crate) now_secs: f64,
    /// Clock at program's last input (`Program::last_input_secs`).
    pub(crate) last_input_secs: f64,
}

impl ProgramFacts {
    /// Facts of a program before its first frame: no device of its own,
    /// an empty screen at one device pixel per epx, clock at 0.
    pub(crate) fn new() -> ProgramFacts {
        let no_edges: EdgesEpx = EdgesEpx::default();
        ProgramFacts { device: None, screen: Screen::of_view(SizeEpx { w: 0.0, h: 0.0 }, 1.0, no_edges), safe: no_edges, now_secs: 0.0, last_input_secs: 0.0 }
    }
}

impl std::ops::Deref for DeviceRef<'_> {
    type Target = dyn DeviceFacts;

    fn deref(&self) -> &(dyn DeviceFacts + 'static) {
        self.facts.device.as_deref().unwrap_or(&NO_DEVICE)
    }
}

impl Default for FixedDeviceFacts {
    /// `FixedDeviceFacts::DEFAULT`.
    fn default() -> FixedDeviceFacts {
        FixedDeviceFacts::DEFAULT
    }
}

impl DeviceFacts for FixedDeviceFacts {
    fn local_date(&self) -> LocalDate {
        self.local_date
    }

    fn system_memory_mb(&self) -> Option<u32> {
        self.system_memory_mb
    }

    fn system_language(&self) -> Option<String> {
        self.system_language.clone()
    }

    fn os(&self) -> Os {
        self.os
    }

    fn is_touch_device(&self) -> bool {
        self.is_touch_device
    }
}
