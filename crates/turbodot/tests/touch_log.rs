//! The reader of Android's touch log (`android/touch_log.rs` over
//! `TouchLog.kt`): every sample comes out with the time the
//! screen took it, its pressure and its tool, in the log's order.

use turbodot::android::touch_log::{read_touch_log, PlatformTouch, SAMPLE_BYTES};
use gogo_ui::{Phase, Tool};
use gogo_ui::PointPx;

const ACTION_DOWN: i32 = 0;
const ACTION_UP: i32 = 1;
const ACTION_MOVE: i32 = 2;
const ACTION_CANCEL: i32 = 3;
const ACTION_POINTER_DOWN: i32 = 5;
const ACTION_POINTER_UP: i32 = 6;
const ACTION_HOVER_MOVE: i32 = 7;
const TOOL_FINGER: i32 = 1;
const TOOL_STYLUS: i32 = 2;
const TOOL_MOUSE: i32 = 3;
const TOOL_ERASER: i32 = 4;

/// One sample as `TouchLog.add` writes it.
#[allow(clippy::too_many_arguments)]
fn log_sample(log: &mut Vec<u8>, time_nanos: i64, pointer_id: i32, action: i32, x: f32, y: f32, pressure: f32, tool_type: i32) {
    log.extend_from_slice(&time_nanos.to_ne_bytes());
    log.extend_from_slice(&pointer_id.to_ne_bytes());
    log.extend_from_slice(&action.to_ne_bytes());
    log.extend_from_slice(&x.to_ne_bytes());
    log.extend_from_slice(&y.to_ne_bytes());
    log.extend_from_slice(&pressure.to_ne_bytes());
    log.extend_from_slice(&tool_type.to_ne_bytes());
    log.extend_from_slice(&0i64.to_ne_bytes());
}

#[test]
fn every_sample_comes_out_in_order_with_the_screens_time_its_pressure_and_its_tool() {
    let mut log: Vec<u8> = Vec::new();
    // A pen lands, two samples of one move event 4 ms apart, a second
    // finger lands and lifts, the pen lifts.
    log_sample(&mut log, 5_000_000_000, 0, ACTION_DOWN, 100.0, 200.0, 0.25, TOOL_STYLUS);
    log_sample(&mut log, 5_004_000_000, 0, ACTION_MOVE, 110.0, 205.0, 0.5, TOOL_STYLUS);
    log_sample(&mut log, 5_008_000_000, 0, ACTION_MOVE, 120.0, 210.0, 0.75, TOOL_STYLUS);
    log_sample(&mut log, 5_010_000_000, 3, ACTION_POINTER_DOWN, 500.0, 600.0, 1.0, TOOL_FINGER);
    log_sample(&mut log, 5_020_000_000, 3, ACTION_POINTER_UP, 501.0, 601.0, 1.0, TOOL_FINGER);
    log_sample(&mut log, 5_030_000_000, 0, ACTION_UP, 120.0, 210.0, 0.0, TOOL_STYLUS);
    assert_eq!(log.len(), 6 * SAMPLE_BYTES);

    let mut samples: Vec<PlatformTouch> = Vec::new();
    read_touch_log(&log, &mut samples);

    let pen = |phase: Phase, x_px: f32, y_px: f32, time_secs: f64, pressure: f32| PlatformTouch { phase, finger: 0, window_px: PointPx::new(x_px, y_px), time_secs, pressure, tool: Tool::Pen };
    let finger = |phase: Phase, x_px: f32, y_px: f32, time_secs: f64| PlatformTouch { phase, finger: 3, window_px: PointPx::new(x_px, y_px), time_secs, pressure: 1.0, tool: Tool::Finger };
    assert_eq!(
        samples,
        vec![
            pen(Phase::Down, 100.0, 200.0, 5.0, 0.25),
            pen(Phase::Move, 110.0, 205.0, 5.004, 0.5),
            pen(Phase::Move, 120.0, 210.0, 5.008, 0.75),
            finger(Phase::Down, 500.0, 600.0, 5.01),
            finger(Phase::Up, 501.0, 601.0, 5.02),
            pen(Phase::Up, 120.0, 210.0, 5.03, 0.0),
        ]
    );
    // The two samples of the one move event are 4 ms apart, as the screen
    // took them: a list's fling speed is the way moved over this time.
    assert!((samples[2].time_secs - samples[1].time_secs - 0.004).abs() < 1e-9);
}

#[test]
fn a_cancel_reaches_every_finger() {
    let mut log: Vec<u8> = Vec::new();
    log_sample(&mut log, 1_000_000_000, 4, ACTION_CANCEL, 10.0, 20.0, 1.0, TOOL_FINGER);
    log_sample(&mut log, 1_000_000_000, 7, ACTION_CANCEL, 30.0, 40.0, 1.0, TOOL_FINGER);
    let mut samples: Vec<PlatformTouch> = Vec::new();
    read_touch_log(&log, &mut samples);
    assert_eq!(samples.iter().map(|s| (s.phase, s.finger)).collect::<Vec<_>>(), vec![(Phase::Cancel, 4), (Phase::Cancel, 7)], "the pages hear the cancel of each finger");
}

#[test]
fn tools_map_and_an_action_that_is_no_touch_is_skipped() {
    let mut log: Vec<u8> = Vec::new();
    log_sample(&mut log, 1, 0, ACTION_DOWN, 0.0, 0.0, 1.0, TOOL_MOUSE);
    log_sample(&mut log, 2, 0, ACTION_HOVER_MOVE, 0.0, 0.0, 1.0, TOOL_MOUSE);
    log_sample(&mut log, 3, 0, ACTION_UP, 0.0, 0.0, 1.0, TOOL_ERASER);
    log_sample(&mut log, 4, 0, ACTION_DOWN, 0.0, 0.0, 1.0, 0);
    let mut samples: Vec<PlatformTouch> = Vec::new();
    read_touch_log(&log, &mut samples);
    assert_eq!(samples.iter().map(|s| (s.phase, s.tool)).collect::<Vec<_>>(), vec![(Phase::Down, Tool::Mouse), (Phase::Up, Tool::Eraser), (Phase::Down, Tool::Finger)]);
}
