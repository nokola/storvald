//! Threads that build GPU pipelines while frames go on, counted so a
//! frame knows when not to hold the GL context.
//!
//! Needed because on GL every pipeline build takes the one GL context,
//! and a frame may hold that context from acquire to present (a GL frame
//! hold: GL then flushes once a frame, not once a call). A build thread
//! then waits for the frame to end. When that frame itself waits for the
//! build thread (a join, a pipeline slot the thread fills), neither
//! moves: after 6 s the build thread gives up and program closes.
//!
//! Two rules keep them apart:
//! - a frame takes no hold while [`any_running`] (the build thread would
//!   wait for whole frames);
//! - a frame about to wait for a build thread lets go of its hold first
//!   ([`let_go_of_frame_hold`]), for a thread started inside that frame,
//!   after its hold began.
//!
//! Nothing here matters on Vulkan: there is no context to hold, and the
//! calls cost an atomic add.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Build threads started and not yet finished.
static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// One build thread in [`any_running`]'s count, from `start` until
/// dropped.
///
/// Make it BEFORE spawning and move it into the thread, so there is no
/// moment when the thread runs uncounted. A spawn that fails drops it with
/// the closure.
pub struct BuildThread(());

impl BuildThread {
    pub fn start() -> BuildThread {
        RUNNING.fetch_add(1, Ordering::SeqCst);
        BuildThread(())
    }
}

impl Drop for BuildThread {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Whether any build thread is still running: a frame must not hold the
/// GL context then.
pub fn any_running() -> bool {
    RUNNING.load(Ordering::SeqCst) > 0
}

/// Ends this thread's GL frame hold, if it has one, so a build thread can
/// take the context. Call before waiting for a build thread.
///
/// The rest of the frame runs without the hold: correct, only slower on
/// phones where each context release costs GPU work (the OnePlus A0001,
/// Adreno 330). The frame's own release after present then finds nothing
/// to release. Does nothing on Vulkan, when nothing is held, or where wgpu
/// has no GL backend (Apple, the web).
#[cfg(any(windows, target_os = "android", target_os = "linux"))]
pub fn let_go_of_frame_hold(device: &wgpu::Device) {
    // SAFETY: only the hal device's context is read; nothing is created or
    // destroyed through it.
    if let Some(hal) = unsafe { device.as_hal::<wgpu::hal::api::Gles>() } {
        hal.context().release_current();
    }
}

/// Does nothing: wgpu has no GL backend here, so no frame holds a context.
#[cfg(not(any(windows, target_os = "android", target_os = "linux")))]
pub fn let_go_of_frame_hold(_device: &wgpu::Device) {}
