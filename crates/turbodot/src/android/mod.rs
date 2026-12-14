//! The engine's side of Android: what Java sends (`PlatformEvent`), the
//! calls into Java (`Android`, built on Android only), the parts an app
//! turns on (`Ads` with the feature `ads`, `Billing` with `billing`), the
//! touch log reader and the key table.
//!
//! Everything but the JNI calls is plain data in and out, so a test on a
//! PC covers it without a phone.

pub mod keys;
pub mod touch_log;

#[cfg(target_os = "android")]
mod jni;

#[cfg(target_os = "android")]
pub use jni::{Android, JavaArg};
/// What Android hands an app's `android_main`: the app's activity and its
/// events. `turbodot::start_on_android` takes it.
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

#[cfg(all(target_os = "android", feature = "ads"))]
mod ads;
#[cfg(all(target_os = "android", feature = "ads"))]
pub use ads::Ads;
#[cfg(all(target_os = "android", feature = "billing"))]
mod billing;
#[cfg(all(target_os = "android", feature = "billing"))]
pub use billing::Billing;
pub use touch_log::PlatformTouch;

/// One insets pass from the OS (TurboDotActivity.onApplyWindowInsets),
/// physical px.
///
/// The display CUTOUT's four edges and the system BARS come apart,
/// because a side inset is read as "the notch is on this side" (S24
/// 2026-09-05: with the bars folded in, the navigation bar on the right of
/// a landscape screen was taken for the cutout and the layout mirrored).
/// The bars' bottom lifts bottom-anchored boxes above the gesture bar, the
/// IME's bottom above a risen keyboard. `window_w/h` is the window's size
/// at this pass: paired with the current surface it shows a stale pass in
/// the middle of a rotation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InsetsReading {
    pub cutout_left: i32,
    pub cutout_top: i32,
    pub cutout_right: i32,
    pub cutout_bottom: i32,
    pub bars_left: i32,
    pub bars_top: i32,
    pub bars_right: i32,
    pub bars_bottom: i32,
    /// The soft keyboard's bottom inset (0 when down). Before API 30 it is
    /// the window's visible-frame bottom: the keyboard PLUS the bar the OS
    /// shows back with it (TurboDotActivity.watchVisibleFrame) — together the
    /// lift a field needs, since the keyboard sits above that bar.
    pub ime_bottom: i32,
    pub window_w: i32,
    pub window_h: i32,
}

/// How a gallery / Save As write ended. Keep the discriminants in sync
/// with PlatformServices.kt's RESULT_* constants (0/1/2): they travel as
/// the first arg of `save_image_completed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SaveResult {
    Ok = 0,
    Canceled = 1,
    Failed = 2,
}

/// One answer or notice from Java, queued from whatever thread produced
/// it and drained on the frame loop: the Rust shape of the signals
/// TurboDot's Java sends through `RustBridge.emit`. The Java side
/// stringifies every arg; [`PlatformEvent::parse`] re-types them, so this
/// enum is the list of names and shapes (keep the Java side in sync).
#[derive(Clone, Debug, PartialEq)]
pub enum PlatformEvent {
    /// One IME edit — the WHOLE text + cursor (autocorrect and swipe
    /// rewrite spans; there are no key events), from TurboDotActivity's
    /// `stateChanged` forward. `dismissed` = the IME closed with it.
    ImeState { text: String, start: usize, end: usize, dismissed: bool },
    /// The IME's editor action key (EditorInfo codes; Done = 6).
    ImeAction { action: i32 },
    /// The soft keyboard's visibility as the OS reports it — a Back
    /// dismiss arrives here, so the app's idea of it stays true.
    ImeVisibility { visible: bool },
    /// Every insets pass, whole (see [`InsetsReading`]).
    Insets(InsetsReading),
    /// One hardware/BT key DOWN (repeats included): the Android keycode,
    /// its meta state and unicode char — winit under GameActivity
    /// delivers no key events, TurboDotActivity forwards them.
    HardwareKey { code: i32, meta: i32, unicode: i32 },
    /// result, saved path/uri, error message ("" if none).
    SaveImageCompleted { result: SaveResult, path: String, error: String },
    /// Local file path ("" = canceled) and EXIF rotation in degrees
    /// (0/90/180/270).
    SelectImageCompleted { path: String, exif_degrees: u32 },
    /// The camera shot's twin: same fields.
    CaptureCameraCompleted { path: String, exif_degrees: u32 },
    /// The device's dialog for a folder closed (`Device::pick_folder`):
    /// the folder picked, `None` when the user picked none.
    FolderPicked { path: Option<std::path::PathBuf> },
    /// The device's dialog for a file closed (`Device::pick_file`): as
    /// `FolderPicked`.
    FilePicked { path: Option<std::path::PathBuf> },
    /// The OS answered a `request_permission` (Android
    /// onRequestPermissionsResult): the permission's full name and
    /// whether the user granted it.
    PermissionResult { permission: String, granted: bool },
    /// The OS laid the window out at another density (Android
    /// onConfigurationChanged; the dpi bucket, 160 = mdpi): a fold to a
    /// panel of another density, or the user's display-size setting. The
    /// engine keeps the value (`Android::dp_scale`); the app may log it.
    DensityChanged { dpi: i32 },
    /// The OS's memory notice with its level (Android onTrimMemory's
    /// `level`; onLowMemory arrives as [`TRIM_MEMORY_RUNNING_CRITICAL`]).
    /// Only [`is_memory_pressure`] levels free anything: the others are
    /// bookkeeping (UI hidden, backgrounded, next to be killed) that the
    /// parked app cannot act on in time anyway.
    TrimMemory { level: i32 },
    /// A signal of the app's own Java or Kotlin, by a name the engine does
    /// not read: its name and its args as they came.
    ///
    /// Needed so an app's own Android code (an ad SDK's answers, a store's)
    /// reaches the app through the same bridge: the app reads the arm with
    /// [`SignalArgs`].
    App { name: String, args: Vec<String> },
}

/// The one onTrimMemory level worth freeing memory for: the app is in
/// the FOREGROUND and the system is critically short, the only notice
/// that reaches a running frame loop.
///
/// The background levels (UI_HIDDEN 20, BACKGROUND 40, MODERATE 60,
/// COMPLETE 80) arrive while the app is parked, so they would be answered
/// on the resume after the squeeze, freeing what the user is back to use
/// (a phone's log showed memory freed on each trip to the photo picker).
///
/// Gotcha: Android 14 stopped sending this level, so on 14+ nothing is
/// freed.
pub const TRIM_MEMORY_RUNNING_CRITICAL: i32 = 15;

/// Whether a trim level is one worth freeing memory for: the
/// foreground-critical notice only (onLowMemory arrives as that level).
pub fn is_memory_pressure(level: i32) -> bool {
    level == TRIM_MEMORY_RUNNING_CRITICAL
}

/// Java's text indices are UTF-16 CODE UNITS; gogo's are chars. The
/// platform seam is the unit boundary: every IME span converts here,
/// never inside gogo. Needed because an emoji is 2 code units but 1
/// char — an unconverted index lands MID-SURROGATE and wedges the IME's
/// editable state (device 2026-09-02: backspace could not delete an
/// emoji). An index inside a surrogate pair floors to the char boundary.
pub fn chars_from_utf16(text: &str, units: usize) -> usize {
    let mut u = 0;
    for (i, c) in text.chars().enumerate() {
        if u + c.len_utf16() > units {
            return i;
        }
        u += c.len_utf16();
    }
    text.chars().count()
}

/// The other direction of [`chars_from_utf16`] — a char index into its
/// UTF-16 code-unit index, for seeding Java's editable state.
pub fn utf16_from_chars(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(|c| c.len_utf16()).sum()
}

#[cfg(test)]
mod unit_tests {
    use super::{chars_from_utf16, utf16_from_chars};

    #[test]
    fn ime_spans_convert_between_utf16_units_and_chars() {
        // "hi😍": h=1, i=1, 😍=2 units — 4 units, 3 chars.
        assert_eq!(chars_from_utf16("hi\u{1F60D}", 4), 3);
        assert_eq!(chars_from_utf16("hi\u{1F60D}", 2), 2);
        assert_eq!(chars_from_utf16("hi\u{1F60D}", 3), 2, "mid-surrogate floors to the char boundary");
        assert_eq!(chars_from_utf16("hi\u{1F60D}", 99), 3, "past the end clamps");
        assert_eq!(utf16_from_chars("hi\u{1F60D}", 3), 4);
        assert_eq!(utf16_from_chars("hi\u{1F60D}", 2), 2);
        assert_eq!(utf16_from_chars("", 0), 0);
    }
}

/// The args of one signal as Java sent them, every one a string, read by
/// place.
///
/// Needed so each signal's parse reads its args the same way: the engine's
/// in [`PlatformEvent::parse`], an app's from [`PlatformEvent::App`].
#[derive(Clone, Copy)]
pub struct SignalArgs<'a>(pub &'a [String]);

impl SignalArgs<'_> {
    /// The arg at `at`; `None` when the signal has fewer.
    pub fn string(&self, at: usize) -> Option<String> {
        self.0.get(at).cloned()
    }

    /// The arg at `at` as a whole number; `None` when missing or not one.
    pub fn int(&self, at: usize) -> Option<i64> {
        self.0.get(at).and_then(|a| a.parse::<i64>().ok())
    }

    /// The arg at `at` as a yes or no: "true" or "1", "false" or "0".
    ///
    /// Gotcha: Kotlin's booleans arrive as "true"/"false", and some
    /// signals send their flags as numbers, so both spellings count.
    pub fn boolean(&self, at: usize) -> Option<bool> {
        match self.0.get(at).map(String::as_str) {
            Some("true") | Some("1") => Some(true),
            Some("false") | Some("0") => Some(false),
            _ => None,
        }
    }
}

impl PlatformEvent {
    /// Re-types a (name, stringified args) signal from the Kotlin bridge.
    /// `None` = malformed args — the caller logs it; a silently dropped
    /// completion would strand a waiting flow. A name this enum does not
    /// list is [`PlatformEvent::App`], for the app to read.
    pub fn parse(name: &str, args: &[String]) -> Option<PlatformEvent> {
        let a = SignalArgs(args);
        Some(match name {
            "save_image_completed" => PlatformEvent::SaveImageCompleted {
                result: match a.int(0)? {
                    0 => SaveResult::Ok,
                    1 => SaveResult::Canceled,
                    _ => SaveResult::Failed,
                },
                path: a.string(1)?,
                error: a.string(2)?,
            },
            "select_image_completed" => PlatformEvent::SelectImageCompleted { path: a.string(0)?, exif_degrees: a.int(1)? as u32 },
            "capture_camera_completed" => PlatformEvent::CaptureCameraCompleted { path: a.string(0)?, exif_degrees: a.int(1)? as u32 },
            "ime_state" => PlatformEvent::ImeState { text: a.string(0)?, start: a.int(1)?.max(0) as usize, end: a.int(2)?.max(0) as usize, dismissed: a.boolean(3)? },
            "ime_action" => PlatformEvent::ImeAction { action: a.int(0)? as i32 },
            "ime_visibility" => PlatformEvent::ImeVisibility { visible: a.boolean(0)? },
            "insets" => PlatformEvent::Insets(InsetsReading {
                cutout_left: a.int(0)? as i32,
                cutout_top: a.int(1)? as i32,
                cutout_right: a.int(2)? as i32,
                cutout_bottom: a.int(3)? as i32,
                bars_left: a.int(4)? as i32,
                bars_top: a.int(5)? as i32,
                bars_right: a.int(6)? as i32,
                bars_bottom: a.int(7)? as i32,
                ime_bottom: a.int(8)? as i32,
                window_w: a.int(9)? as i32,
                window_h: a.int(10)? as i32,
            }),
            "key" => PlatformEvent::HardwareKey { code: a.int(0)? as i32, meta: a.int(1)? as i32, unicode: a.int(2)? as i32 },
            "permission_result" => PlatformEvent::PermissionResult { permission: a.string(0)?, granted: a.boolean(1)? },
            "density" => PlatformEvent::DensityChanged { dpi: a.int(0)? as i32 },
            "trim_memory" => PlatformEvent::TrimMemory { level: a.int(0)? as i32 },
            _ => PlatformEvent::App { name: name.to_string(), args: args.to_vec() },
        })
    }
}

/// An OS-decoded image (`decode_image_downscaled`): RGBA8, plus the EXIF
/// rotation the caller still has to apply (decode does not rotate).
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub exif_degrees: u32,
    pub rgba: Vec<u8>,
}
