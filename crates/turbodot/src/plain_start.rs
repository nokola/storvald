//! `start` and `start_on_android`: a program that is its pages alone, in
//! a window on a PC or as an Android app.

#[cfg(not(target_os = "android"))]
use std::path::PathBuf;
use std::sync::Arc;

use winit::event_loop::EventLoop;

use crate::app::App;
use crate::hooks::{GpuStartCx, GpuStartHooks, Hooks};
use crate::screen::SizeEpx;
use crate::start_options::StartOptions;
use crate::Program;
use crate::start::Loop;

impl StartOptions {
    /// A window on a PC titled `title`, `w_epx` x `h_epx` epx when it
    /// opens, and the defaults otherwise (`StartOptions::default`).
    ///
    /// Needed so a program's start is one line:
    /// `turbodot::start(StartOptions::window("Notes", SizeEpx::new(960.0, 640.0)), program)`.
    pub fn window(title: &str, size: SizeEpx) -> StartOptions {
        StartOptions { title: title.to_string(), window_size: Some(size), ..StartOptions::default() }
    }
}

/// Runs `program` in a window on a PC until the window closes: the loop
/// (`Loop`) with no work of an app's own beside its pages (`NoHooks`).
///
/// Needed so a program that is its pages alone starts with one call, with
/// no device and no hooks to make. A program with work of its own makes an
/// `Loop` with its own hooks instead. On Android an app starts from its
/// `android_main`, with `start_on_android`.
///
/// The loop keeps its files (a save's answer, a picture a page saves) in
/// the user's folder for app data, in a folder named `options.title`:
/// `%LOCALAPPDATA%\<title>` on Windows.
///
/// That folder also gets `crash.txt`, the note of a crash
/// (`take_crash_note`), and `log.txt`, what the program and TurboDot warned of
/// in this run, unless the program set a logger of its own first.
///
/// WARNING: call it on the program's main thread; it does not return
/// before the window is closed. A PC with no GPU the engine can draw with
/// keeps the window on `options.background`.
///
/// With the cargo feature `updates` it also answers the check of a new version
/// (`updates::SELF_CHECK`) with no window, and starts the program again once
/// an update is in place.
///
/// Returns why no event loop could be had, or why the new version did not
/// start; on Android, at once, that an app starts from `android_main` there.
pub fn start<A: App>(options: StartOptions, program: Program<A>) -> Result<(), String> {
    // The project's code is live: the loop is one that was compiled before.
    #[cfg(feature = "live")]
    {
        crate::live::start(options, program)
    }
    #[cfg(not(feature = "live"))]
    start_with_hooks(options, program, NoHooks)
}

/// As `start`, with work of the program's own in the loop (`Hooks`).
///
/// Needed for a program whose own threads wake its window: `hooks` keeps
/// the waker (`Cx::waker`) in `Hooks::started`. A thread that reads a file
/// or waits for another program then has the window draw its news, and the
/// window draws nothing meanwhile.
///
/// Returns as `start` does.
pub fn start_with_hooks<A: App>(options: StartOptions, program: Program<A>, hooks: impl Hooks<A>) -> Result<(), String> {
    // As in `start`.
    #[cfg(feature = "live")]
    {
        crate::live::start_with_hooks(options, program, hooks)
    }
    #[cfg(not(feature = "live"))]
    run_in_window(options, program, hooks)
}

/// Makes the window and its loop, and runs `program` in it until it closes.
///
/// Returns as `start` does.
pub(crate) fn run_in_window<A: App>(options: StartOptions, program: Program<A>, hooks: impl Hooks<A>) -> Result<(), String> {
    if cfg!(target_os = "android") {
        let _ = (options, program, hooks);
        return Err("on Android an app starts from its `android_main`, with `turbodot::start_on_android`".to_string());
    }
    #[cfg(not(target_os = "android"))]
    {
        let mut program: Program<A> = program;
        #[cfg(feature = "updates")]
        if std::env::args_os().skip(1).eq([crate::updates::SELF_CHECK]) {
            let size: SizeEpx = options.window_size.unwrap_or(SizeEpx::new(960.0, 640.0));
            for _ in 0..2 {
                program.frame(size, 1.0 / 60.0);
            }
            println!("{}", crate::updates::starts_line(&options.title));
            return Ok(());
        }
        let event_loop: EventLoop<()> = new_event_loop().map_err(|e| format!("no event loop: {e}"))?;
        let data_dir: PathBuf = options.data_folder.clone().unwrap_or_else(|| app_data_dir(&options.title));
        let _ = std::fs::create_dir_all(&data_dir);
        crate::panic::note_panics(data_dir.join(crate::notes_on_disk::CRASH_FILE));
        crate::notes_on_disk::log_to_folder(&data_dir);
        program.add_symbol_font();
        let saved = Loop::new(Arc::new(crate::device::DesktopDevice::new(data_dir.clone())), options, program, hooks).run_and_save(event_loop);
        crate::panic::forget_panics(&data_dir);
        saved.let_go();
        // An update put a new program in this one's place.
        #[cfg(feature = "updates")]
        if crate::updates::is_restart_asked() {
            return crate::updates::start_again();
        }
    }
    Ok(())
}

/// The OS's events for this program. On a Mac a program inside another one has
/// no icon in the Dock, and leaves that one in front.
#[cfg(not(target_os = "android"))]
fn new_event_loop() -> Result<EventLoop<()>, winit::error::EventLoopError> {
    #[cfg(target_os = "macos")]
    if std::env::var_os(crate::inside::VARIABLE).is_some() {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        return EventLoop::builder().with_activation_policy(ActivationPolicy::Accessory).with_activate_ignoring_other_apps(false).build();
    }
    EventLoop::new()
}

/// Runs `program` as an Android app until the app ends: the loop (`Loop`)
/// with no work of an app's own beside its pages (`NoHooks`), on the
/// activity Android handed `android_main`.
///
/// Needed so a program that is its pages alone is an Android app with one
/// call; `cargo turbodot android apk` makes the rest of the app from the
/// facts in its `Cargo.toml`:
///
/// ```text
/// #[cfg(target_os = "android")]
/// #[unsafe(no_mangle)]
/// fn android_main(app: turbodot::android::AndroidApp) {
///     let options: StartOptions = StartOptions { title: "Notes".to_string(), ..StartOptions::default() };
///     turbodot::start_on_android(app, options, program().expect("the pages can be shown"));
/// }
/// ```
///
/// The engine's log lines (`TURBODOT_BOOT` and the rest) go to the phone's
/// log at info, tagged `options.title`, unless the app set a logger of its
/// own first. A panic writes its note to `crash.txt` in the app's files
/// folder (`panic::install_panic_hook`).
///
/// WARNING: ends the process when the loop returns. Android keeps a
/// process alive after `android_main` returns, and the next tap on the
/// app's icon would attach a new activity to it with no loop: the app
/// stuck on its first screen.
#[cfg(target_os = "android")]
pub fn start_on_android<A: App>(app: crate::android::AndroidApp, options: StartOptions, program: Program<A>) -> ! {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag(options.title.clone()));
    let event_loop: EventLoop<()> = EventLoop::builder().with_android_app(app.clone()).build().expect("Android hands an app one event loop");
    let phone: Arc<crate::android::Android> = Arc::new(crate::android::Android::new(app));
    crate::panic::install_panic_hook(phone.data_dir().join("crash.txt"));
    Loop::new(phone, options, program, NoHooks).run(event_loop);
    std::process::exit(0)
}

/// Hooks of a program that is its pages alone: every hook does nothing,
/// and the GPU start builds nothing (`start`, `start_on_android`).
///
/// Needed because the loop (`Loop`) always takes an app's hooks; a program
/// with no work of its own hands it this.
pub struct NoHooks;

impl<A: App> Hooks<A> for NoHooks {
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
/// the place the OS keeps app data. A program keeps files of its own
/// there too (its settings): it asks with the title it starts with.
///
/// Returns the folder; the caller makes it.
#[cfg(not(target_os = "android"))]
pub fn app_data_dir(title: &str) -> PathBuf {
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

/// The folder a program that runs live (`rinko run`) may keep its files in, in
/// the project's `target`: `target/rinko/player/<package>/data`. Every live run
/// has the same one. `None`: the program does not run live.
///
/// Needed by a program that is in use while its code is worked on: in
/// `app_data_dir` the two would write over each other's files.
///
/// Returns the folder; the caller makes it.
#[cfg(not(target_os = "android"))]
pub fn live_data_dir() -> Option<PathBuf> {
    if !cfg!(feature = "live") {
        return None;
    }
    live_data_dir_of(&std::env::current_exe().ok()?)
}

/// `live_data_dir` of the program in this file: `target/rinko/player/<package>/…`,
/// or `target/rinko/player-without-live/<package>/…` while crates that are compiled
/// otherwise run live too.
///
/// Needed because a save in such a crate starts the program again from the other
/// folder. Its data has to be there still. Rinko never empties the first folder.
#[cfg(not(target_os = "android"))]
fn live_data_dir_of(program: &std::path::Path) -> Option<PathBuf> {
    let folder: &std::path::Path = program.parent()?;
    Some(folder.parent()?.with_file_name("player").join(folder.file_name()?).join("data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a program that runs live comes back without its files because a save
    /// has Rinko start it from its other folder.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn a_live_program_has_one_data_folder() {
        let rinko: PathBuf = ["app", "target", "rinko"].iter().collect();
        let data: PathBuf = rinko.join("player").join("moon").join("data");
        for folder in ["player", "player-without-live"] {
            assert_eq!(live_data_dir_of(&rinko.join(folder).join("moon").join("moon.exe")), Some(data.clone()));
        }
    }
}
