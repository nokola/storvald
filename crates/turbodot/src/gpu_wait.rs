//! Waiting until the GPU has finished submitted work: a readback's map, a
//! test's check.
//!
//! Needed because one waiting poll is not one wait on every driver:
//! - wgpu's GL backend waits about 2.1 s at most, then returns
//!   `PollError::Timeout` (wgpu-hal 30.0.1 `gles/fence.rs` clamps the wait
//!   to `i32::MAX` ns for `glClientWaitSync`; Vulkan really waits). Code
//!   that `.expect()`s that poll closes program on a slow GL phone: user
//!   finishes a stroke, program freezes for 2 s and is gone.
//! - PowerVR C-Series Vulkan driver (Pixel 10 and 11 on Android 17, driver
//!   25.3) answers a 2-second wait with `Timeout` AT ONCE while the work
//!   still runs. Taking that for a lost context closes program 2 s after
//!   the wait.

use std::time::{Duration, Instant};

/// How long [`wait_for_gpu`] keeps asking before it gives up on a GPU
/// that never answers.
pub const GPU_WAIT_DEADLINE_S: u64 = 10;

/// A timed-out wait that came back faster than this did not wait at all: a
/// real GL timeout takes the full 2.1 s, a real Vulkan one `ONE_POLL_S`.
const INSTANT_RETURN_MS: u64 = 10;

/// Pause before asking again after a wait that came back at once.
///
/// Needed because a driver that answers at once answers EVERY wait at
/// once: without a pause the loop asks thousands of times a second until
/// the work lands.
const INSTANT_RETURN_PAUSE_MS: u64 = 1;

/// How long ONE waiting poll may block before [`wait_for_gpu`] looks at
/// its deadline again.
///
/// Needed because a poll without a timeout never comes back from a Vulkan
/// or Direct3D 12 driver whose work never finishes: the thread waits
/// inside the driver for good, `GPU_WAIT_DEADLINE_S` is never checked, and
/// user has a frozen program (on a PC: a test run that never ends). GL
/// gives up after 2.1 s by itself; this makes every backend do it.
const ONE_POLL_S: u64 = 2;

/// Blocks until the GPU has finished all submitted work, so a buffer map
/// asked for before the call is ready to read after it. `what` names the
/// wait in the log and the panic ("canvas readback").
///
/// Needed because one waiting poll is not enough: on GL it times out after
/// about 2.1 s, on other backends after `ONE_POLL_S`, a slow phone's work
/// can take longer than that, and one Vulkan driver hands back a timeout
/// at once with the work still running (module comment). We ask again
/// until the work is done.
///
/// The guarantee stops at `GPU_WAIT_DEADLINE_S`: a GPU that has not
/// finished by then panics with `what` in the message, so a hung driver
/// shows as a named crash, not as a silent "app not responding". The
/// message says whether the waits really waited or ALL came back at once
/// (GL reported WAIT_FAILED, a lost context, a submission without a
/// fence), so a crash report tells the two apart.
///
/// Every wait that needed more than one poll logs a `TURBODOT_GPU_WAIT`
/// line with how long it took and how it went: how slow a phone really
/// is, and which drivers refuse to wait.
pub fn wait_for_gpu(device: &wgpu::Device, what: &str) {
    let started: Instant = Instant::now();
    let deadline: Duration = Duration::from_secs(GPU_WAIT_DEADLINE_S);
    let mut timed_out: u32 = 0;
    let mut at_once: u32 = 0;
    loop {
        let asked: Instant = Instant::now();
        match device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(ONE_POLL_S)) }) {
            Ok(_) => {
                if timed_out + at_once > 0 {
                    log::warn!("TURBODOT_GPU_WAIT {what}: done after {} ms ({timed_out} timed-out waits, {at_once} waits that came back at once)", started.elapsed().as_millis());
                }
                return;
            }
            Err(wgpu::PollError::Timeout) => {
                let came_back_at_once: bool = asked.elapsed() < Duration::from_millis(INSTANT_RETURN_MS);
                if came_back_at_once {
                    at_once += 1;
                } else {
                    timed_out += 1;
                }
                let waited: Duration = started.elapsed();
                assert!(waited < deadline,
                    "{what}: the GPU did not finish within {GPU_WAIT_DEADLINE_S} s ({timed_out} timed-out waits, {at_once} waits that came back at once) — {}",
                    if timed_out == 0 { "every wait came back at once: GL reported WAIT_FAILED or the submission's fence is missing (lost GL context?)" } else { "hung driver" });
                if came_back_at_once {
                    if at_once == 1 {
                        log::warn!("TURBODOT_GPU_WAIT {what}: the wait came back at once, asking again");
                    }
                    std::thread::sleep(Duration::from_millis(INSTANT_RETURN_PAUSE_MS));
                } else {
                    log::warn!("TURBODOT_GPU_WAIT {what}: still waiting after {} ms ({timed_out} timed-out waits)", waited.as_millis());
                }
            }
            Err(e) => panic!("{what}: waiting for the GPU failed: {e}"),
        }
    }
}
