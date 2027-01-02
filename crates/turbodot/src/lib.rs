//! TurboDot: an app and game engine built for AI agents.
//!
//! TurboDot is in development (<https://github.com/nokola/storvald>).
//!
//! A program on TurboDot is pages. Each page is a `.gogo` file and a
//! struct, and the engine does the rest: the window, the back stack,
//! pages that come and go as their files say.
//!
//! ```text
//! // build.rs: compiles every page in ui/ when the program is built
//! fn main() { turbodot::build::pages("ui"); }
//!
//! // main.rs
//! turbodot::built_pages!();               // the module `ui`
//! fn main() -> Result<(), String> {
//!     let mut program: Program<AppState> = Program::new(&ui::BUILT, AppState::default(), HomePage)?;
//!     program.follow_page_files();        // a save of a page's file shows in the open window
//!     turbodot::start(StartOptions::window("Notes", 960.0, 640.0), program)
//! }
//!
//! // home_page.rs; its picture is ui/home_page.gogo
//! impl Page<AppState> for HomePage {
//!     const PAGE: &'static BuiltPage = &PAGE;
//!     type Handler = Handler;
//!     fn show(&mut self, host: &mut Host<AppState>) { .. }
//!     fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
//!         match event.handler {
//!             Handler::AddNote => host.nav.go(EditPage::new(host.app.notes.len())),
//!         }
//!     }
//! }
//! ```
//!
//! `examples/notes` in the repository is a whole program in this shape.
//!
//! - [`Page`] and [`CachedPage`]: what a client writes per page. [`Host`]
//!   is what a page gets with every call: `host.app` (program-wide state),
//!   `host.ui` (the page's nodes), `host.nav` (open a page, ask for back),
//!   `host.fonts` (add a font no page's file names: one the user picks).
//!   A page that lets the page under it show, such as a dialog, says
//!   `const KIND: PageKind = PageKind::Overlay;`.
//! - Work that is the whole program's and no page's goes to its state,
//!   the struct every page reaches as `host.app`: it writes [`App`]
//!   (`paused` to save what the user would lose, `frame` for a model
//!   stepped whichever page shows, `gpu_ready`, `memory_low`,
//!   `image_shared_in`, `idle_work`), and reaches the pages from there
//!   ([`AppHost`]). A state with none of it writes
//!   `impl turbodot::App for AppState {}`. Every live page hears what
//!   happens to the program too: `Page::paused`, `quitting` and
//!   `focus_lost` before its state, so the state saves what the pages
//!   just ended; `resumed`, `screen_changed` and `memory_low` right
//!   after it. A page with work that would be lost keeps the window open
//!   to ask first (`Page::may_close`), and closes it with
//!   `host.platform.close_window()`.
//! - A page reads the screen it is laid out against and the program's
//!   clock through its host's device: `host.device.screen()` (size in
//!   device pixels, device pixels per epx, which way a phone is held),
//!   `host.device.safe()` (the safe edges `padding=safe` uses),
//!   `host.device.now_secs()`, `host.device.last_input_secs()`,
//!   `host.device.rest_secs()` (0 while a finger is down). The state's
//!   host has the same five.
//! - A page whose file is picked while the program runs, as a gallery of
//!   an app's pages picks one by its name, is a [`FileOnlyPage`]:
//!   `host.nav.go(FileOnlyPage::new(&ui::help_page::PAGE))`. It has no
//!   code, so its buttons do nothing; it shows its root even when its
//!   file opens it hidden. A file the program was not built with, as a
//!   tool's preview of a `.gogo` file being written, is one too:
//!   `FileOnlyPage::with_files(PageWithFiles::read(compiled, &[res_folder]))`,
//!   the page compiled alone with the pictures and fonts it names read
//!   from its own folders.
//! - One page behind several others (a painting, a game's world) is the
//!   backdrop page: `host.nav.set_backdrop(..)` says which. A page drawn
//!   on it says `backdrop` in its file (`page { backdrop  View root
//!   { … } }`). The engine draws the backdrop page once, still, under
//!   that page and no page between. A page that shows it in one of its
//!   boxes only says which (`backdrop in=picture`): the engine lays the
//!   backdrop page out in that box, on whole device pixels.
//!   `host.with_backdrop` calls into it. The page on top hears its
//!   signals when its line says so (`backdrop page="board_page.gogo",
//!   on:marked=BoardMarked`). `examples/backdrop` shows it.
//! - A host that has a touch's place in the screen's own pixels hands it
//!   with [`Program::pointer_px`]: a box gets those numbers unchanged
//!   (`PointerSample::window_px`), beside its place in epx.
//! - A page with a part its own code draws (a painting, a game's world)
//!   has a `Surface` there in its file. `Surface draw=picture` shows a
//!   texture the page draws in `before_draw`, in the pass that draws
//!   every page, with no copy. `Surface draw=commands` shows gogo draw
//!   commands the page writes in `draw_surface`. `Surface draw=gpu` is
//!   where the page makes GPU draw calls of its own in that same pass
//!   (`draw_surface_gpu`): 3D, a shader of its own. The engine calls
//!   none of them while another page covers the page.
//! - [`Program`] runs the pages with no window and no GPU: a touch goes in
//!   as numbers, and what the pages show is read back. A test and an AI
//!   agent drive a program exactly as a user would.
//! - [`start()`] shows a `Program` in a window on a PC. Esc and a mouse's
//!   back button are the back request. On Android an app's `android_main`
//!   calls `start_on_android` instead. [`Loop`] is that same loop with an
//!   app's own work beside its pages ([`hooks::Hooks`]) and the device it
//!   runs on ([`device::Device`]), on a PC and on Android.
//!   [`start_options::StartOptions`] is what a start asks: the window's
//!   title and size, the GPU's backends, a frame saved to a PNG.
//!   The loop draws no frame while nothing on screen can change: no
//!   finger is down, no input came in the last moment, no page moves,
//!   and neither the state nor a page needs more (`App::needs_frames`,
//!   `Page::needs_frames`, asked at the frame's end). The
//!   loop then does the state's idle work, a piece every few ms
//!   (`App::idle_work`), and waits: a PC's for the OS's next event, a
//!   phone's until the user acts.
//! - [`Gpu`] is a device with no window. [`Gpu::draw_program`] draws a
//!   program's pages to a [`Picture`] with the renderer a window uses, to
//!   check pixels or to save a PNG and look at it.
//! - [`gpu_start`] holds what a GPU start decides by: the backends to ask
//!   for, the device to ask for, whether a GPU can draw with a program's
//!   own texture formats, the Vulkan drivers known to be bad, and the file
//!   a phone keeps its backend in. [`gpu_wait`] waits for the GPU's work the same way
//!   on every driver; [`build_threads`] counts the threads that build
//!   pipelines, so a GL frame knows when not to hold the context.
//! - [`pictures`] holds how a program's pictures get their sizes and
//!   their pixels. A `Program` does it by itself: a page names
//!   `res://assets/x.png` and the picture shows.
//! - [`build`] holds what a client's `build.rs` calls.
//! - [`alloc_count`] counts heap allocations, for a test that says "this
//!   frame allocates nothing".
//! - [`pages`] holds the page stack a `Program` is built on, for a host
//!   that lays out and draws its pages its own way.
//! - A page that comes back after a phone's OS ended the program writes
//!   [`Restorable`]: what it keeps, and how it is made again from that.
//!   The loop saves the pages to a file when the program is sent away
//!   and makes them again at a start after the OS ended it; a host with
//!   a loop of its own calls [`Program::save_pages`] and
//!   [`Program::restore_pages`].
//! - A page asks the device for a photo, for a folder or a file, to save
//!   or share a picture, to open a link, and so on, with `host.platform`
//!   ([`Platform`]); it hears a photo in `Page::image_picked` and a save's
//!   answer in `Page::image_saved`, also after the OS ended the program
//!   meanwhile, and a folder or a file in `Page::folder_picked` or
//!   `Page::file_picked` (the OS's own dialog on a PC, cargo feature
//!   `dialogs`).
//!   The host carries the ask out ([`Program::take_platform_ask`]) and
//!   hands the answer back ([`Program::image_picked`],
//!   [`Program::image_saved`]).
//! - A page asks to hear music with `host.sound` ([`Sound`]): the loop
//!   plays it on a thread of its own (cargo feature `sound`), and a test
//!   reads what plays with no sound device ([`Program::music`]).
//! - A page asks to hear when something in a folder changes with
//!   `host.files` ([`Files`]), and hears it in `Page::files_changed`: the
//!   loop watches on a thread of its own (cargo feature `file_watch`),
//!   and a test says what changed with no disk
//!   ([`Program::files_changed`]).
//! - [`android`] is the engine's side of an Android phone: the calls into
//!   TurboDot's Java (`android/` beside this crate's `src/`), what the
//!   Java sends back, the touch log's reader and the key table.
//!   [`panic`] holds the one sanctioned catch and the panic hook.
//! - A page switches the program's language with `host.language`
//!   ([`Language`]), once the app handed the function that gives a
//!   language's texts ([`Program::set_translations`]); [`script_fonts`]
//!   holds the font a language's script needs.
//!
//! Cargo features: `window` (the default) adds `start` and `Loop`; `gpu`
//! adds `Gpu`;
//! `ui` is `Program` and the pages alone, with no window and no GPU crate.
//! `ads` gives an `AdBanner` box of a page the banner of the app's ad
//! service (`AdService`), and on Android the ads part (`android::Ads`);
//! `billing` the billing part (`android::Billing`), whose answers
//! (`PurchaseEvent`) are built without it too. `web_pictures` (on by
//! default) loads the web pictures a page's Markdown names
//! (`![words](https://…)`) with a web client of its own certificates,
//! its key exchange post-quantum (`aws-lc-rs`, a C library built with
//! the program); without it they show their words. `recycle_bin` (on by
//! default) is the PC's bin for what a person deletes ([`recycle_bin`]).
//! `updates` has a program on a PC find its new versions on a web server and
//! start again as the new one (`StartOptions::updates_from`,
//! `host.updates`).
//! A build script takes `turbodot` with `default-features = false`, which
//! builds gogo's language and nothing else. With `hot-reload`, the pages
//! of a debug build follow their `.gogo` files while the program runs.
//! `live` is for the program Rinko builds: the project's own code changes in
//! it while it runs.
//!
//! # Your app's icon
//!
//! An app gives its icon once, as a picture and a color, in its
//! Cargo.toml:
//!
//! ```toml
//! [package.metadata.turbodot.icon]
//! picture = "icon/notes.svg"   # an SVG, drawn on nothing
//! background = "#1E2A44"       # the color behind it
//! web = "../website"           # a homepage's pictures go here; optional
//! ```
//!
//! Every icon is drawn from these: the picture on a plate of the color,
//! with rounded corners.
//! - Android: `cargo turbodot android ...` draws the launcher's pictures
//!   at every build. Nothing to check in. An app with Android pictures of
//!   its own names them in `[package.metadata.turbodot.android.icon]`,
//!   and they win.
//! - Windows: `cargo turbodot icons` writes `icon/notes.ico` beside the
//!   picture, to check in; run it again after a change to the picture or
//!   the color. The build script puts it into the program, with the
//!   program's name and its version from Cargo.toml
//!   ([`build::windows_program`]):
//!
//!   ```text
//!   fn main() {
//!       turbodot::build::pages("ui");
//!       turbodot::build::windows_program(turbodot::build::WindowsProgram { name: "Notes", icon: "icon/notes.ico" });
//!   }
//!   ```
//!
//!   Explorer, Start and the taskbar show the icon, and Task Manager the
//!   name. The window shows the icon on its title bar and in Alt+Tab with
//!   no code: `start` loads it from the program, again on a screen of
//!   another scale.
//! - A homepage: with `web`, `cargo turbodot icons` writes `icon.svg`,
//!   `favicon.ico`, `apple-touch-icon.png` and `og.png` (the picture
//!   beside a shared link) into that folder.
//!
//! macOS, Linux, and Windows with the GNU linker get no icon yet.
//!
//! # Your app's assets
//!
//! Pictures and sounds go into the crate's `assets/` folder. An
//! `assets.toml` at its top makes it the program's asset folder: each
//! picture and sound in it goes into the program, with a Rust name the
//! build checks. The build script's `turbodot` line needs
//! `features = ["import"]`.
//!
//! ```text
//! assets/assets.toml
//! assets/icons/folder-open.svg    ui::assets::icons::FOLDER_OPEN, an ImageKey
//! assets/music/Theme Song.mp3     ui::assets::music::THEME_SONG, its bytes
//! ```
//!
//! `assets.toml` also says how each file is imported, for a folder, a
//! pattern of files or one file:
//!
//! ```toml
//! loading = "lazy"           # decoded on a thread: shows a frame late
//!
//! [[rule]]
//! files = "levels/forest/**"
//! load_group = "forest"      # loads with the forest: ui::load_groups::FOREST
//!
//! [file."icons/sky.svg"]
//! svg = "picture"            # pixels drawn at the build, for a blur
//! ```
//!
//! - An SVG is drawn as outlines at the size a page shows it, sharp at
//!   any size, into the texture that holds letters; the CPU first frame
//!   shows the same pixels. A filter, text or a picture inside is refused
//!   with a code (`docs/asset-errors.md`).
//! - `cargo turbodot assets why <file>` prints each setting of a file
//!   with the `file:line` it came from.
//! - A page loads a group ahead with `host.assets.load_group`, hears
//!   `Page::group_loaded` once each picture is on the GPU, reads
//!   `host.assets.group_progress` for a loading bar, and frees the group
//!   with `host.assets.unload_group`.
//!
//! Every setting, the order a setting is decided in, and the rules of
//! the Rust names: `docs/assets.md` in TurboDot's repository.

// This crate under its own name, as a client names it.
//
// Needed for built pages included inside this crate (the loop's test page,
// `tests/loop_page/`): their code names `turbodot::Built` and
// `turbodot::gogo`.
extern crate self as turbodot;

#[cfg(feature = "ui")]
mod access;
#[cfg(all(feature = "accessibility", any(target_os = "windows", target_os = "macos")))]
mod access_kit;
#[cfg(all(feature = "window", not(all(feature = "accessibility", any(target_os = "windows", target_os = "macos")))))]
#[path = "access_kit/none.rs"]
mod access_kit;
#[cfg(feature = "ads")]
mod ads;
#[cfg(feature = "ui")]
pub mod box_lines;
pub mod alloc_count;
#[cfg(feature = "ui")]
mod app;
#[cfg(feature = "window")]
pub mod android;
mod billing;
pub mod build;
#[cfg(feature = "import")]
pub mod import;
#[cfg(feature = "gpu")]
pub mod build_threads;
#[cfg(feature = "live")]
pub mod live;
#[cfg(feature = "ui")]
mod debug_painting;
#[cfg(feature = "window")]
pub mod device;
#[cfg(feature = "window")]
mod device_asks;
#[cfg(feature = "ui")]
mod device_facts;
#[cfg(feature = "window")]
pub mod four_finger;
#[cfg(feature = "gpu")]
mod gpu;
#[cfg(feature = "gpu")]
pub mod gpu_start;
#[cfg(feature = "gpu")]
pub mod gpu_wait;
#[cfg(feature = "ui")]
mod guest_input;
#[cfg(feature = "window")]
pub mod hooks;
#[cfg(feature = "window")]
pub mod inside;
#[cfg(feature = "ui")]
mod language;
#[cfg(all(feature = "window", not(target_os = "android")))]
mod notes_on_disk;
pub mod orientation;
#[cfg(feature = "ui")]
mod new_version;
#[cfg(feature = "ui")]
mod page;
#[cfg(all(feature = "recycle_bin", not(target_os = "android")))]
pub mod recycle_bin;
#[cfg(feature = "ui")]
mod page_with_files;
#[cfg(feature = "ui")]
mod page_ui;
#[cfg(feature = "ui")]
pub mod pages;
#[cfg(feature = "window")]
pub mod panic;
#[cfg(feature = "ui")]
mod picture;
#[cfg(feature = "ui")]
pub mod pictures;
#[cfg(feature = "ui")]
mod load_groups;
#[cfg(feature = "window")]
mod plain_start;
#[cfg(feature = "ui")]
mod platform;
#[cfg(feature = "ui")]
mod files;
#[cfg(feature = "ui")]
mod find_bar;
#[cfg(all(feature = "file_watch", not(target_os = "android")))]
mod file_watcher;
#[cfg(feature = "ui")]
mod sound;
#[cfg(all(feature = "sound", not(target_os = "android")))]
mod sound_player;
#[cfg(feature = "ui")]
mod program;
#[cfg(feature = "ui")]
mod restore;
#[cfg(all(test, feature = "ui"))]
mod same_layout;
pub mod screen;
#[cfg(feature = "ui")]
pub mod script_fonts;
#[cfg(feature = "window")]
mod start;
#[cfg(feature = "ui")]
mod text_pictures;
#[cfg(feature = "window")]
pub mod start_options;
#[cfg(feature = "ui")]
mod title_bar;
#[cfg(all(feature = "updates", not(target_os = "android")))]
pub mod updates;
#[cfg(feature = "ui")]
mod waker;
#[cfg(feature = "ui")]
mod whole_file;
#[cfg(feature = "ui")]
mod zoom_levels;
#[cfg(feature = "window")]
mod window_color;
#[cfg(all(feature = "window", not(target_os = "android")))]
mod window_place;
#[cfg(feature = "ui")]
mod door;
#[cfg(feature = "ui")]
mod windows;
#[cfg(feature = "window")]
mod dropped;
#[cfg(all(feature = "gpu", not(target_os = "android")))]
mod cpu_frame;
#[cfg(all(feature = "gpu", not(target_os = "android")))]
#[doc(hidden)]
pub use cpu_frame::{debug_cpu_picture, debug_cpu_picture_of_lists};

/// gogo, the UI language pages are written in, under TurboDot's own name:
/// client has one dependency line and names no gogo crate.
pub use gogo_ui as gogo;
/// The pixels a text's size in epx is drawn at, on a screen of so many
/// pixels per epx (`TextPx::from_epx`).
///
/// Needed by a page that draws letters in a `Surface` and counts their
/// places itself, such as a terminal: the engine cuts a size down to a
/// quarter pixel, and letters counted at another size lie beside the drawn
/// ones.
#[cfg(feature = "ui")]
pub use gogo_text::TextPx;
/// Texture a page hands `PageUi::set_picture_texture`: its own, wrapped
/// to say what its texels hold.
#[cfg(feature = "gpu")]
pub use gogo_wgpu::Tex_Image_Straight_Srgb_4xU8_RGBA;
/// One rectangle of such a texture (`Tex_Image_Straight_Srgb_4xU8_RGBA::slice`),
/// for `PageUi::set_picture_texture` too.
#[cfg(feature = "gpu")]
pub use gogo_wgpu::Tex_ImageSlice_Straight_Srgb_4xU8_RGBA;
/// Whether a page drew into a texture since it last handed it over: an argument
/// of `PageUi::set_picture_texture`.
#[cfg(feature = "gpu")]
pub use gogo_wgpu::Pixels;
/// Texture `PageUi::draw_to_texture` returns: nodes drawn over nothing,
/// wrapped to say that its colors are multiplied by alpha.
#[cfg(feature = "gpu")]
pub use gogo_wgpu::Tex_Tile_Premul_Srgb_4xU8_RGBA;
/// Where a `Surface draw=gpu` is drawn this frame: what
/// `Page::draw_surface_gpu` gets with its target.
#[cfg(feature = "gpu")]
pub use gogo_wgpu::SurfacePlace;
/// What `Page::draw_surface_gpu` asks for the pass to draw in, when it
/// has something to draw.
#[cfg(feature = "gpu")]
pub use gogo_wgpu::SurfaceTarget;
/// wgpu, which a page draws its own textures with, under TurboDot's own
/// name: client names no wgpu version.
#[cfg(feature = "gpu")]
pub use wgpu;

#[cfg(feature = "ads")]
pub use ads::{AdBannerPlace, AdEvent, AdService, ConsentDebugGeography};
pub use billing::PurchaseEvent;
#[cfg(feature = "gpu")]
pub use gpu::{DEPTH_FORMAT, Gpu, depth_attachment, depth_buffer};
#[cfg(feature = "ui")]
pub use picture::{Buf_Straight_Srgb_4xU8_RGBA, Picture};
#[cfg(feature = "ui")]
pub use app::{App, AppHost, AppPlatform};
#[cfg(feature = "ui")]
pub use debug_painting::DebugPainting;
#[cfg(feature = "ui")]
pub use device_facts::{DeviceFacts, DeviceRef, FixedDeviceFacts, LocalDate, Os};
pub use gogo_ui::{MotionSetting, MotionSettings, OsMotion, PageTransitionTuning};
#[cfg(feature = "ui")]
pub use language::Language;
#[cfg(all(feature = "window", not(target_os = "android")))]
pub use notes_on_disk::take_crash_note;
#[cfg(feature = "ui")]
pub use waker::Waker;
#[cfg(feature = "ui")]
pub use whole_file::{flush_soon, write_whole};
#[cfg(feature = "ui")]
pub use zoom_levels::{PageZoom, WheelStep, ZoomLevels, ZoomPart};
#[cfg(feature = "ui")]
pub use page::{AsCachedPage, AsFileOnlyPage, AsPage, Back, BuiltPage, CachedPage, ChildPageBoxId, FileOnlyPage, Fonts, Host, IntoPage, Nav, OffScreenPage, Page, PageBox, PageDirection, PageEvent, PageGpu, PageKind};
#[cfg(feature = "ui")]
pub use pages::{MarkLook, PageFit, PictureFile, TexturePlacement};
#[cfg(feature = "ui")]
pub use page_with_files::{PageFile, PageWithFiles};
#[cfg(feature = "ui")]
pub use page_ui::Layout;
#[cfg(feature = "ui")]
pub use platform::{is_web_or_mail, mime_type_of, ClipboardAct, PickedImage, Platform, PlatformAsk, SaveFailure, SavePlace, SavedImage, SharedImage};
#[cfg(feature = "ui")]
pub use files::{Files, FilesAsk};
#[cfg(feature = "ui")]
pub use find_bar::{FindBar, FindBarEvent, FindCount};
#[cfg(feature = "ui")]
pub use new_version::{NewVersion, Release, Updates, UpdatesAsk};
#[cfg(feature = "ui")]
pub use sound::{Music, Sound, SoundAsk};
#[cfg(feature = "ui")]
pub use title_bar::TitleBarPart;
#[cfg(feature = "ui")]
pub use windows::{PaneWindowView, StaysOver, WindowId, WindowName, WindowOptions, WindowsAsk};
#[cfg(feature = "ui")]
pub use program::{Built, EditBarPage, Program};
#[cfg(feature = "ui")]
pub use load_groups::{Assets, GroupProgress, LoadGroup, PictureLoad, PictureLoads};
#[cfg(feature = "ui")]
pub use restore::{Restorable, SaveHost, SavedPages};
#[cfg(feature = "window")]
pub use plain_start::{start, start_with_hooks, NoHooks};
#[cfg(all(feature = "window", not(target_os = "android")))]
pub use plain_start::{app_data_dir, live_data_dir};
#[cfg(all(feature = "window", target_os = "android"))]
pub use plain_start::start_on_android;
#[cfg(feature = "live")]
pub use live::Loop;
#[cfg(all(feature = "window", not(feature = "live")))]
pub use start::Loop;
#[cfg(feature = "window")]
pub use start_options::{DrawWith, StartOptions};

/// What a file with a page needs: `use turbodot::prelude::*;`.
#[cfg(feature = "ui")]
pub mod prelude {
    pub use crate::pages::{PageUi, TexturePlacement};
    pub use crate::Layout;
    pub use crate::{StaysOver, WindowName, WindowOptions};
    pub use crate::{Back, BuiltPage, CachedPage, DeviceFacts, Fonts, GroupProgress, Host, Language, LoadGroup, LocalDate, MotionSetting, MotionSettings, Music, OffScreenPage, Os, OsMotion, Page, PageEvent, PageGpu, PageKind, PageTransitionTuning, PageZoom, PickedImage, Restorable, SaveFailure, SaveHost, SavePlace, SavedImage, Waker, WheelStep, ZoomLevels, ZoomPart};
    pub use gogo_ui::rich::{LinkId, RichStr, RichText, TextFormat};
    pub use gogo_ui::runtime::{Item, ItemKey, ItemValue, RowAtTop};
    pub use gogo_ui::{SavedBox, SavedLayout, SavedPart, SavedWindow};
    pub use gogo_ui::{Buttons, CommandSurface, DeadZone, DragLabel, EventKind, FontKey, GpuSurface, HoverPhase, Mods, MouseCursor, NodeId, Phase, PictureSurface, PointerSample, SurfaceCommands, Tool};
    pub use gogo_ui::{ReadText, TextReader};
    pub use gogo_ui::{Dp, EdgesEpx, Epx, Mpx, PointEpx, PointPx, Px, PxPerEpx, RectEpx, SizeEpx, WholeSizePx, prop};
    pub use gogo_ui::{Widget, WidgetCx, WidgetEvent, WidgetSet, WidgetShape};
}
