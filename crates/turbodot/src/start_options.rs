//! What a start asks of the engine besides its program and hooks: the
//! window's title and background, how big an epx is, the GPU's backends,
//! features and GL's debug calls, a frame saved to a PNG, and the checks a
//! dev run turns on.

use std::path::PathBuf;

use crate::gpu_start::GlDebugCalls;

use gogo_ui::WholeSizePx;
use crate::screen::{EdgesEpx, PointEpx, SizeEpx, UiScale};
use gogo_ui::PxPerEpx;

/// What a start asks of the engine (`Loop::new`).
///
/// Needed so an app's dev runs reach the engine as one value, whatever
/// sets them: a PC run's command line (`StartOptions::from_args`), or the
/// choices a phone build bakes in, since an Android app has no command
/// line.
#[derive(Clone, Debug, PartialEq)]
pub struct StartOptions {
    /// The window's title.
    pub title: String,
    /// The folder the program keeps its files in: the window's place, the
    /// pages it had open. `None`: the OS's folder for an app of this title
    /// (`app_data_dir`).
    ///
    /// Needed by a second run of one program that must leave the first
    /// one's files as they are: a new version tried beside the one in use.
    pub data_folder: Option<PathBuf>,
    /// The window's size when it opens on a PC, in epx at the screen's
    /// own scale (`UiScale::Density`); None for the system's choice. A
    /// shot's `--size` wins. A phone's window is its screen.
    pub window_size: Option<SizeEpx>,
    /// The window opens on a PC where it was when the program ended: its
    /// size, its place, and maximized if it was. `window_size` is then a
    /// first start's.
    ///
    /// Kept in `window.json` in the program's data folder, written when
    /// the window loses the keyboard and when it closes. A place no screen
    /// shows any more (a screen that was taken away) is not used. A run
    /// that hears no earlier run (`hears_earlier_runs`) neither reads nor
    /// writes it.
    ///
    /// Gotcha: on Linux with Wayland the OS places every window; the size
    /// is kept.
    pub remembers_window: bool,
    /// The color behind the pages, where none draws. On Windows also the
    /// window's color before its first frame, when the first page's root
    /// has no opaque `background=` of its own.
    pub background: wgpu::Color,
    /// How big an epx is.
    pub ui_scale: UiScale,
    /// The GPU backends asked for (`--backend gles|gl|vulkan|dx12`); None
    /// for the engine's choice (`start_backends`).
    pub backends: Option<wgpu::Backends>,
    /// Whether wgpu's GL backend hands the driver the names of passes,
    /// buffers and textures. A store build turns them off: they show only
    /// in a GPU capture tool, and one driver crashed copying them
    /// (`GlDebugCalls`).
    pub gl_debug_calls: GlDebugCalls,
    /// The GPU features the app's own drawing needs, beyond what pages
    /// need (none). A GPU that lacks one is refused at the start, named
    /// (`turbodot::gpu_start::device_descriptor`).
    pub gpu_features: wgpu::Features,
    /// A frame saved to a PNG, after which the app ends (`--shot <file>`).
    pub shot: Option<Shot>,
    /// Whether the run takes what an earlier run left with the device: a
    /// save's or a pick's answer that came after the OS ended the app, a
    /// photo another app shared, and the pages the user had open then.
    /// Such a run also keeps its own pages in a file for the next one,
    /// each time the app is sent away.
    ///
    /// Needed off for a check's run (a shot, a fixture): it must look the
    /// same every time, and must not take an answer meant for the user's
    /// own run.
    pub hears_earlier_runs: bool,
    /// Where the program's new versions come from (`Release::of_build`): it
    /// looks there once its window shows and every six hours, and a page offers
    /// what it found (`Host::updates`). `None`: nowhere.
    ///
    /// Needs the cargo feature `updates`, on Windows, macOS and Linux; a build
    /// without it looks nowhere. A run that hears no earlier run
    /// (`hears_earlier_runs`) does not look either.
    pub updates_from: Option<crate::Release>,
    /// Who draws the window's frames (`--draw-with gpu|cpu-then-gpu`).
    pub draw_with: DrawWith,
    /// How the windows are painted while somebody looks for a mistake
    /// (`--debug-repaint-everything`, `--debug-flash-repaints`).
    pub debug_painting: crate::DebugPainting,
    /// The checks a dev run turns on.
    pub tests: StartTests,
}

/// Who draws a window's frames.
///
/// Needed because a graphics card's driver takes about 300 ms to start,
/// and a page is laid out and drawn on the CPU in 10: with the CPU
/// drawing first, a window opens with its page in it.
///
/// A `--shot` run draws with the GPU alone whatever this says: its
/// picture is the GPU's.
///
/// `Cpu`, the CPU alone with no GPU started, is not here because the CPU
/// cannot draw everything yet. A page's parts it leaves out show with
/// the GPU's first frame, and with no GPU they would never show. Left to
/// do before `Cpu` can be added: pictures, gradients, arcs, stretched
/// text, carets and selections, boxes and texts that are turned, swung
/// or wedge-clipped, letters too big for a sheet, and a page an app
/// draws with its own GPU code, which the CPU has no way to draw at all.
/// A test that draws every example page both ways and finds them equal
/// comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawWith {
    /// The GPU alone. Until its first frame the window has its first
    /// page's color on Windows, and nothing elsewhere.
    ///
    /// For an app whose first page is its own GPU drawing: a CPU frame
    /// would show the controls around an empty middle.
    Gpu,
    /// On Windows the CPU draws every frame until the GPU's first frame
    /// is ready, and the GPU every frame from then on; a PC whose GPU
    /// never starts keeps the CPU. On every other system this is `Gpu`:
    /// the CPU's road to a window is built for Windows alone. A program
    /// inside another one (`inside`) starts on the CPU on each of them.
    ///
    /// WARNING: on Windows the pages get frames before the GPU is there
    /// (`Hooks::gpu_ready`, `App::gpu_ready`), where `Gpu` gives them
    /// none. The CPU does not draw everything (`Cpu` above): what it
    /// leaves out shows with the GPU's first frame, and one start line
    /// names it.
    #[default]
    CpuThenGpuOnWindows,
    // Cpu: see the enum's own text.
}

impl DrawWith {
    /// The value a `--draw-with` name stands for: `gpu`, `cpu-then-gpu`.
    ///
    /// Returns None for any other name: the default.
    pub fn named(name: &str) -> Option<DrawWith> {
        match name {
            "gpu" => Some(DrawWith::Gpu),
            "cpu-then-gpu" => Some(DrawWith::CpuThenGpuOnWindows),
            _ => None,
        }
    }
}

impl StartOptions {
    /// Reads the engine's flags off a command line, and nothing else: an
    /// app reads its own flags and its build's baked values on top.
    pub fn from_args(args: &[String]) -> StartOptions {
        let shot: Option<Shot> = Shot::from_args(args);
        StartOptions {
            ui_scale: UiScale::Density,
            backends: flag_value(args, "--backend").as_deref().and_then(backends_named),
            draw_with: flag_value(args, "--draw-with").as_deref().and_then(DrawWith::named).unwrap_or_default(),
            hears_earlier_runs: shot.is_none(),
            shot,
            debug_painting: crate::DebugPainting { repaint_everything: has_flag(args, "--debug-repaint-everything"), flash_repaints: has_flag(args, "--debug-flash-repaints") },
            tests: StartTests {
                panic: has_flag(args, "--panic-test"),
                known_bad_driver: has_flag(args, "--known-bad-driver-test"),
                surface_lost: has_flag(args, "--surface-lost-test"),
                dx12_refused: has_flag(args, "--dx12-refuse-test"),
            },
            ..StartOptions::default()
        }
    }

    /// The backends a GPU start asks wgpu for: the ones named, else
    /// Vulkan alone on Android.
    ///
    /// Needed because asking for every backend on Android also starts
    /// EGL, 50 to 100 ms of start nobody sees; a phone with no Vulkan
    /// still gets GL (`Loop::start_gpu`). Elsewhere None, wgpu's own
    /// choice, which Windows narrows to Direct3D 12 alone first
    /// (`starts_on_dx12_alone`).
    pub fn start_backends(&self) -> Option<wgpu::Backends> {
        self.backends.or(if cfg!(target_os = "android") { Some(wgpu::Backends::VULKAN) } else { None })
    }
}

impl Default for StartOptions {
    /// A window titled "TurboDot" on black, of the system's size and not
    /// remembered, its files in the OS's folder for its title, an epx
    /// at the screen's density, the engine's backends with GL's debug
    /// calls on and no features of the app's, the CPU drawing until the
    /// GPU's first frame on Windows, no shot, earlier runs heard, updates from
    /// nowhere, no debug painting and no checks.
    fn default() -> StartOptions {
        StartOptions {
            title: "TurboDot".to_string(),
            data_folder: None,
            window_size: None,
            remembers_window: false,
            background: wgpu::Color::BLACK,
            ui_scale: UiScale::default(),
            backends: None,
            gl_debug_calls: GlDebugCalls::On,
            gpu_features: wgpu::Features::empty(),
            shot: None,
            hears_earlier_runs: true,
            updates_from: None,
            draw_with: DrawWith::default(),
            debug_painting: crate::DebugPainting::default(),
            tests: StartTests::default(),
        }
    }
}

/// The backends a `--backend` name stands for: `gles` or `gl`, `vulkan`,
/// `dx12`.
///
/// Returns None for any other name: the engine's choice.
pub fn backends_named(name: &str) -> Option<wgpu::Backends> {
    match name {
        "gles" | "gl" => Some(wgpu::Backends::GL),
        "vulkan" => Some(wgpu::Backends::VULKAN),
        "dx12" => Some(wgpu::Backends::DX12),
        _ => None,
    }
}

/// A dev run that saves one frame to a PNG, then ends the app.
///
/// Needed for pictures a check compares with earlier ones or with another
/// app's: a fixed window size and epx, no entrance motion, no stats on
/// screen. The picture waits for the app (`Hooks::is_ready_for_shot`), by
/// default for `frames` frames after a gesture's (`Shot::is_due`).
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// Where the PNG goes (`--shot <file>`).
    pub out: PathBuf,
    /// The window's size (`--size 720x1560`, the default).
    pub size: WholeSizePx,
    /// Device pixels per epx (`--epx 2`, the default).
    pub px_per_epx: PxPerEpx,
    /// Frames drawn after a gesture's, before the picture (`--frames 8`,
    /// the default).
    pub frames: u32,
    /// Press here and take the picture while held (`--hold x,y`).
    pub hold: Option<PointEpx>,
    /// Press and release here, then take the picture (`--tap x,y`).
    pub tap: Option<PointEpx>,
    /// Flip every page that declares this arrangement after the first
    /// frame (`--go <name>`), so a page shows a pose of its own with no
    /// code of it running.
    pub arrangement: Option<String>,
    /// Pretend insets on the screen's edges (`--safe l,t,r,b`), as a
    /// phone's cutout gives.
    pub safe: EdgesEpx,
    /// Print every named node's rectangle with the picture (`--rects`):
    /// the numbers behind a picture's diff.
    pub rects: bool,
}

impl Shot {
    /// The shot a command line asks for with `--shot <file>`.
    ///
    /// Returns None without `--shot`.
    pub fn from_args(args: &[String]) -> Option<Shot> {
        let out: String = flag_value(args, "--shot")?;
        Some(Shot::from_args_saved_to(args, PathBuf::from(out)))
    }

    /// A shot saved to `out`, its other flags read off a command line.
    ///
    /// Needed for an app whose own flag starts a shot with no `--shot`,
    /// saved under a name of the app's choosing.
    pub fn from_args_saved_to(args: &[String], out: PathBuf) -> Shot {
        let pair = |flag: &str, sep: char| -> Option<(f32, f32)> {
            let v: String = flag_value(args, flag)?;
            let (a, b) = v.split_once(sep)?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        };
        let point = |(x, y): (f32, f32)| PointEpx::new(x, y);
        let size: WholeSizePx = pair("--size", 'x').map(|(w, h)| WholeSizePx { w: w as u32, h: h as u32 }).unwrap_or(WholeSizePx { w: 720, h: 1560 });
        let safe: EdgesEpx = flag_value(args, "--safe")
            .map(|v| {
                let parts: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                let part = |i: usize| parts.get(i).copied().unwrap_or(0.0);
                EdgesEpx::new(part(0), part(1), part(2), part(3))
            })
            .unwrap_or_default();
        Shot {
            out,
            size,
            px_per_epx: PxPerEpx(flag_value(args, "--epx").and_then(|v| v.parse().ok()).unwrap_or(2.0)),
            frames: flag_value(args, "--frames").and_then(|v| v.parse().ok()).unwrap_or(8),
            hold: pair("--hold", ',').map(point),
            tap: pair("--tap", ',').map(point),
            arrangement: flag_value(args, "--go"),
            safe,
            rects: has_flag(args, "--rects"),
        }
    }

    /// Whether a shot that waits its frames is due at frame `frame`, the
    /// first frame drawn being 1.
    ///
    /// Frame 1 lays the pages out; frame 2 flips an arrangement and
    /// presses (`hold`, `tap`); frame 3 lifts a tap; `frames` more let
    /// what moved settle.
    pub fn is_due(&self, frame: u32) -> bool {
        frame >= self.frames + 3
    }
}

/// The checks a dev run turns on: each makes a fault on purpose, so the
/// way out of it can be seen working on a device where the fault is rare.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StartTests {
    /// `--panic-test`: a panic on the first GPU frame. Checks the panic
    /// hook (`crash.txt` gets a backtrace) and the kept symbols.
    pub panic: bool,
    /// `--known-bad-driver-test`: any Vulkan driver counts as known bad, so
    /// the start goes to GL before the Vulkan device exists. Checks the
    /// switch to GL on a phone whose driver is fine.
    pub known_bad_driver: bool,
    /// `--surface-lost-test`: the 300th drawn frame's acquire counts as
    /// lost, once. Checks that a lost surface is made anew and drawing
    /// goes on.
    pub surface_lost: bool,
    /// `--dx12-refuse-test`: on Windows, the start on Direct3D 12 alone
    /// counts as refused. Checks the start with every backend that
    /// follows.
    pub dx12_refused: bool,
}

/// The word after `flag` on a command line.
fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

/// Whether a command line has `flag`.
fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}
