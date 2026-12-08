//! Touch samples as a platform logs them, and the reader of Android's log
//! (`TouchLog.kt`).
//!
//! The reader is plain bytes in, samples out, so a test on the PC covers it
//! without a phone.

use gogo_ui::{Phase, PointPx, Tool};

/// One touch sample as the platform took it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformTouch {
    pub phase: Phase,
    /// The platform's pointer id: the same from a finger's down to its up.
    /// `gogo_ui::MOUSE_ID` for a desktop's mouse.
    pub finger: u64,
    /// Place in the window, from its top left corner.
    pub window_px: PointPx,
    /// When the screen took the sample, seconds on a clock that only runs
    /// forward. Two samples compare; a sample and another clock do not.
    ///
    /// A desktop has no such time from winit: there it is when the app got
    /// the event.
    pub time_secs: f64,
    /// The platform's number, unchanged. 1 where the device measures none.
    pub pressure: f32,
    pub tool: Tool,
}

/// Bytes of one sample in Android's log (`TouchLog.SAMPLE_BYTES`).
pub const SAMPLE_BYTES: usize = 40;

// Android MotionEvent actions a touch log holds.
const ACTION_DOWN: i32 = 0;
const ACTION_UP: i32 = 1;
const ACTION_MOVE: i32 = 2;
const ACTION_CANCEL: i32 = 3;
const ACTION_POINTER_DOWN: i32 = 5;
const ACTION_POINTER_UP: i32 = 6;

// Android MotionEvent tool types.
const TOOL_TYPE_STYLUS: i32 = 2;
const TOOL_TYPE_MOUSE: i32 = 3;
const TOOL_TYPE_ERASER: i32 = 4;

/// Reads `bytes`, whole samples of Android's log oldest first, into `into`.
///
/// A sample with an action that is no down, move, up or cancel is skipped.
pub fn read_touch_log(bytes: &[u8], into: &mut Vec<PlatformTouch>) {
    for sample in bytes.chunks_exact(SAMPLE_BYTES) {
        let time_nanos: i64 = i64::from_ne_bytes(sample[0..8].try_into().unwrap());
        let pointer_id: i32 = i32::from_ne_bytes(sample[8..12].try_into().unwrap());
        let action: i32 = i32::from_ne_bytes(sample[12..16].try_into().unwrap());
        let x_px: f32 = f32::from_ne_bytes(sample[16..20].try_into().unwrap());
        let y_px: f32 = f32::from_ne_bytes(sample[20..24].try_into().unwrap());
        let pressure: f32 = f32::from_ne_bytes(sample[24..28].try_into().unwrap());
        let tool_type: i32 = i32::from_ne_bytes(sample[28..32].try_into().unwrap());
        let phase: Phase = match action {
            ACTION_DOWN | ACTION_POINTER_DOWN => Phase::Down,
            ACTION_MOVE => Phase::Move,
            ACTION_UP | ACTION_POINTER_UP => Phase::Up,
            ACTION_CANCEL => Phase::Cancel,
            _ => continue,
        };
        let tool: Tool = match tool_type {
            TOOL_TYPE_STYLUS => Tool::Pen,
            TOOL_TYPE_MOUSE => Tool::Mouse,
            TOOL_TYPE_ERASER => Tool::Eraser,
            _ => Tool::Finger,
        };
        let time_secs: f64 = time_nanos as f64 / 1e9;
        into.push(PlatformTouch { phase, finger: pointer_id.max(0) as u64, window_px: PointPx::new(x_px, y_px), time_secs, pressure, tool });
    }
}
