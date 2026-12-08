//! The desktop device's touch log (`device.rs`, `DesktopDevice`): the
//! platform fixture's synthetic touches come out as samples, as on a
//! phone.

use turbodot::android::PlatformTouch;
use turbodot::gogo::{Phase, Tool};
use gogo_ui::PointPx;

// Android MotionEvent actions, as `debug_dispatch_touch` takes them.
const ACTION_DOWN: i32 = 0;
const ACTION_MOVE: i32 = 2;
const ACTION_CANCEL: i32 = 3;
const ACTION_HOVER_MOVE: i32 = 7;

/// The desktop device logs the platform fixture's synthetic touches
/// (`debug_dispatch_touch`) as samples and hands them out once, as the
/// phone's log does: the fixture's touch check runs on a PC too.
#[cfg(not(target_os = "android"))]
#[test]
fn the_desktop_stand_ins_debug_touches_come_out_as_samples_once() {
    use turbodot::device::{DesktopDevice, Device};
    let device = DesktopDevice::new(std::env::temp_dir());
    device.debug_dispatch_touch(ACTION_DOWN, 5.0, 5.0);
    device.debug_dispatch_touch(ACTION_MOVE, 6.0, 6.0);
    device.debug_dispatch_touch(ACTION_HOVER_MOVE, 7.0, 7.0); // no touch: skipped
    device.debug_dispatch_touch(ACTION_CANCEL, 6.0, 6.0);
    let mut samples: Vec<PlatformTouch> = Vec::new();
    device.take_touch_samples(&mut samples);
    assert_eq!(samples.iter().map(|s| (s.phase, s.finger, s.window_px, s.tool)).collect::<Vec<_>>(), vec![(Phase::Down, 0, PointPx::new(5.0, 5.0), Tool::Finger), (Phase::Move, 0, PointPx::new(6.0, 6.0), Tool::Finger), (Phase::Cancel, 0, PointPx::new(6.0, 6.0), Tool::Finger)]);
    assert!(samples[0].time_secs <= samples[2].time_secs, "the samples' times run forward");
    device.take_touch_samples(&mut samples);
    assert_eq!(samples.len(), 3, "a second take hands out nothing new");
}
