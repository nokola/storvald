//! `start`: a program that is its pages alone, in a window on a PC.

use std::path::PathBuf;
use std::sync::Arc;

use winit::event_loop::EventLoop;

use crate::device::DesktopDevice;
use crate::hooks::{GpuStartCx, GpuStartHooks, Hooks};
use crate::screen::SizeEpx;
use crate::start_options::StartOptions;
use crate::{App, Program};

impl StartOptions {
    /// A window on a PC titled `title`, `w_epx` x `h_epx` epx when it
    /// opens, and the defaults otherwise (`StartOptions::default`).
    ///
    /// Needed so a program's start is one line:
    /// `turbodot::start(StartOptions::window("Notes", 960.0, 640.0), program)`.
    pub fn window(title: &str, w_epx: f32, h_epx: f32) -> StartOptions {
        StartOptions { title: title.to_string(), window_size: Some(SizeEpx { w: w_epx, h: h_epx }), ..StartOptions::default() }
    }
}

/// Runs `program` in a window on a PC until the window closes: the loop
/// (`App`) with no work of an app's own beside its pages (`NoHooks`).
///
/// Needed so a program that is its pages alone starts with one call, with
/// no device and no hooks to make. A program with work of its own, or one
/// on Android, makes an `App` with its own hooks instead.
///
/// The loop keeps its files (a save's answer, a picture a page saves) in
/// the user's folder for app data, in a folder named `options.title`:
/// `%LOCALAPPDATA%\<title>` on Windows.
///
/// WARNING: call it on the program's main thread; it does not return
/// before the window is closed. A PC with no GPU the engine can draw with
/// keeps the window on `options.background`.
///
/// Returns why no event loop could be had.
pub fn start<A: 'static>(options: StartOptions, program: Program<A>) -> Result<(), String> {
    let event_loop: EventLoop<()> = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
    let data_dir: PathBuf = app_data_dir(&options.title);
    let _ = std::fs::create_dir_all(&data_dir);
    App::new(Arc::new(DesktopDevice::new(data_dir)), options, program, NoHooks).run(event_loop);
    Ok(())
}

/// Hooks of a program that is its pages alone: every hook does nothing,
/// and the GPU start builds nothing (`start`).
///
/// Needed because the loop (`App`) always takes an app's hooks; a program
/// with no work of its own hands it this.
pub struct NoHooks;

impl<A: 'static> Hooks<A> for NoHooks {
    type GpuStart = NoHooks;

    fn gpu_start(&mut self) -> NoHooks {
        NoHooks
    }
}

impl GpuStartHooks for NoHooks {
    type Parts = ();

    fn build_parts(&mut self, _gpu: &GpuStartCx<'_>) {}
}

/// The folder a PC keeps an app's own files in, for the app named `title`:
/// `%LOCALAPPDATA%\<title>` on Windows, `~/Library/Application
/// Support/<title>` on a Mac, `$XDG_DATA_HOME/<title>` (else
/// `~/.local/share/<title>`) elsewhere. The system's temporary folder when
/// the OS names none.
///
/// Needed so two programs started with `start` keep their files apart, in
/// the place the OS keeps app data.
///
/// Returns the folder; the caller makes it.
fn app_data_dir(title: &str) -> PathBuf {
    // A title may hold letters a file name cannot ("Notes: today").
    let name: String = title.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base: Option<PathBuf> = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library").join("Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|home| home.join(".local").join("share")))
    };
    base.unwrap_or_else(std::env::temp_dir).join(name)
}
