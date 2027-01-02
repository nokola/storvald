//! A program's pages with no window: back stack, page cache, pages on
//! their way in and out.

use gogo_ui::prop;

use std::any::TypeId;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gogo_text::TextEngine;
use gogo_ui::page::StaticPage;
use gogo_ui::reload::{BuildTables, Reloader, Sources};
use gogo_ui::Color_Straight_Srgb_4xU8_RGBA;
use gogo_ui::page::PageSlot;
use gogo_ui::{Buttons, CapturedMouse, Draw, Event, EventList, ImageKey, Key, Locale, MOUSE_ID, Mods, NO_NODE, NodeId, NodeName, Orientation, Phase, PointPx, RectEpx, ScreenClass, Touch};

use crate::Waker;
use crate::app::{App, AppHost, AppPlatform};
use crate::device_facts::{DeviceFacts, DeviceRef, NO_DEVICE, ProgramFacts};
use crate::door::{Own, door, own};
use crate::guest_input::ForGuest;
use crate::language::{Language, Languages};
use crate::load_groups::{Assets, GroupAsks, PictureLoads};
#[cfg(feature = "gpu")]
use crate::page::PageGpu;
use crate::page::{Back, Fonts, Host, IntoPage, KeptOffScreen, MakePage, Nav, OffScreenPage, OtherLivePages, PageKind, PageObject, Request, SignalsToHear};
use crate::page_ui::MiddleButton;
use crate::pages::{PageFit, PageUi, PageId, PagePlatform, PagePose, PageStack, UiAssets, is_same_locale};
use crate::picture::Picture;
use crate::platform::{PickedImage, Platform, PlatformAsk, PlatformAsks, SaveFailure, SavedImage, SharedImage};
use crate::restore::{Restorable, Restorer, SaveHost, SavedFile, SavedPage, SavedPages, WaitingAsk};
use crate::screen::{EdgesEpx, Screen, SizeEpx};
use crate::script_fonts::ScriptFont;
use crate::files::{Files, FilesAsk, FilesAsks};
use crate::new_version::{NewVersion, Updates, UpdatesAsk, UpdatesState};
use crate::sound::{Music, Sound, SoundAsk, SoundAsks};
use gogo_ui::{Epx, EpxPerDp, ItemKey, MotionSettings, OsMotion, PointEpx, PxPerEpx, StrId, WholeSizePx, ZoomBy};

#[cfg(feature = "live")]
mod live_change;
mod move_page;
#[cfg(feature = "live")]
pub(crate) use live_change::BuildMarks;
mod open_inside;
mod pane_drag;
pub(crate) use pane_drag::AskedPaneDrag;
mod pane_windows;
mod window_pages;
pub(crate) use window_pages::WindowPages;
mod windows;
use windows::Windows;
use crate::windows::WindowId;
#[cfg(test)]
mod same_layout_test;
#[cfg(all(test, feature = "window"))]
mod windows_test;
#[cfg(all(test, feature = "window"))]
pub(crate) mod pane_drag_test;
#[cfg(all(test, feature = "window"))]
pub(crate) mod pane_windows_test;

/// Root of a page: first node of its file.
const ROOT: NodeId = NodeId::new(0);

/// What build wrote for a program: `ui::BUILT`, added to built pages by
/// `turbodot::build::pages`.
#[derive(Clone, Copy)]
pub struct Built {
    /// (key, file bytes) of every font a page names. First one draws every
    /// text that names no font.
    pub fonts: &'static [(&'static str, &'static [u8])],
    /// gogo's tables of the build: pages, keys, pictures.
    pub tables: &'static BuildTables<'static>,
    /// Pictures every line marks `release=unused` (the build's
    /// `RELEASE_UNUSED`): they leave the GPU once no live page names
    /// them.
    pub release_unused: &'static [ImageKey],
    /// What `assets.toml` says of when pictures load: the ones that load
    /// late, and the load groups (the build's `PICTURE_LOADS`).
    /// `PictureLoads::NONE` for a build with no `assets.toml`.
    pub loads: PictureLoads,
    /// Folder the pages' files were in at build.
    pub folder: &'static str,
    /// True when a page of the build has a `Surface draw=gpu,
    /// depth=true` (the build's `HAS_DEPTH_SURFACE`): every frame of the
    /// program then has a depth buffer. False: none is ever made.
    pub has_depth_surface: bool,
    /// gogo's edit bar as the build compiled it (module `gogo_edit_bar`).
    pub edit_bar: EditBarPage,
}

/// gogo's edit bar (Cut, Copy, Paste, All) as one build compiled it: its
/// page and the nodes a host drives.
///
/// Needed because gogo compiles the bar into every build against that
/// build's translation keys (`gogo_ui::build_pages`), so its labels follow
/// the program's language. A host that shows the bar over a field's
/// long-press raise finds it here, whatever the app.
#[derive(Clone, Copy)]
pub struct EditBarPage {
    pub page: &'static StaticPage,
    /// Row holding the buttons: docked against the field.
    pub bar: NodeId,
    pub cut: NodeId,
    pub copy: NodeId,
    pub paste: NodeId,
    pub all: NodeId,
}

/// What a page on its way does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Opened page comes in: its `forward_enter` plays.
    ComesIn,
    /// Page under a leaving fullscreen page comes back: its `back_enter`
    /// plays.
    ComesBack,
    /// Page leaves: its `back_exit` plays, or its `forward_exit` when
    /// another page takes its place. Then page is off screen.
    Leaves,
    /// Page a fullscreen page opened over: its `forward_exit` plays, and
    /// page stays under that one.
    IsCovered,
    /// Page plays its transition again where it stands
    /// (`Nav::replay_page_transition`): its exit slot, then its enter
    /// slot, forward or back. Which plays now: the way's slot.
    PlaysAgain,
}

/// Pixels per epx a page kept off screen is laid out at
/// (`Nav::keep_off_screen`).
///
/// Needed as one fixed scale: such a page has no screen, and is drawn
/// at a scale each draw names (`TexturePlacement::px_per_epx`). Laid
/// out at the window's scale, its texts would be measured for a screen
/// it is never shown on, and differ from phone to phone.
const OFF_SCREEN_PX_PER_EPX: PxPerEpx = PxPerEpx::ONE;

/// How many times in one frame `Page::after_layout` calls are made
/// again for pages laid out by what an earlier such call asked of `Nav`.
///
/// Needed as a limit: two pages that tell each other something in
/// `after_layout` at every call would never end a frame.
const AFTER_LAYOUT_ROUNDS: u32 = 4;

/// How often in one frame a program asks its pages for flips of
/// arrangements that landed (`Program::tell_settled_arrangements`).
///
/// Needed because code that hears one may flip again with no motion,
/// and that flip lands in the same frame: each round lays pages out
/// again. Code that flips at every landing would never end the frame;
/// past this many rounds the next frame asks.
const SETTLED_ARRANGEMENT_ROUNDS: u32 = 4;

/// How an opened page comes on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrival {
    /// Its `forward_enter` plays, and each visible node's `on:show` at
    /// its first open: `Nav::go`.
    Plays,
    /// In place at once, nothing plays: a page that comes back
    /// (`Program::restore_pages`). The user left the program with it on
    /// screen.
    InPlace,
}

/// Whether `list`, a list by page's id, says true for page `id`. A list
/// shorter than the id says false.
///
/// Needed because such a list is made as long as the highest page that
/// ever needed it, and no longer: a program with no page asleep
/// allocates none of them.
#[inline]
fn is_set(list: &[bool], id: PageId) -> bool {
    list.get(id.index()).copied().unwrap_or(false)
}

/// `rect` with its two corners taken through `to`: a box of a page's
/// layout as the window shows it (`PageUi::to_window`), or a box of the
/// window as a page's layout has it (`PageUi::to_page`).
fn rect_between(rect: RectEpx, to: impl Fn(PointEpx) -> PointEpx) -> RectEpx {
    let (from, until): (PointEpx, PointEpx) = (to(PointEpx { x: rect.x, y: rect.y }), to(PointEpx { x: rect.right(), y: rect.bottom() }));
    RectEpx { x: from.x, y: from.y, w: until.x - from.x, h: until.y - from.y }
}

/// The place of page `id` in `list`, a list by page's id, made long
/// enough for it.
fn slot_of<T: Clone + Default>(list: &mut Vec<T>, id: PageId) -> &mut T {
    if list.len() <= id.index() {
        list.resize(id.index() + 1, T::default());
    }
    &mut list[id.index()]
}

/// Calls the project's own code: `call` runs a function of a page's or of the
/// state's, and returns what it returned.
///
/// Needed in a build with the cargo feature `live`, where a panic in that code
/// must not end the program (`live::call_or`): it returns `instead` then, and
/// calls none of that code again until the next change is in. In every other
/// build this is the call alone, and a panic goes on its way.
#[inline(always)]
fn call_project<R>(instead: R, call: impl FnOnce() -> R) -> R {
    #[cfg(feature = "live")]
    return crate::live::call_or(instead, call);
    #[cfg(not(feature = "live"))]
    {
        let _ = instead;
        call()
    }
}

/// What the program saved of a page asleep that it freed when memory
/// was short (`Program::free_pages_asleep`).
struct SavedAsleep {
    /// The page whose box kept it, the box, and the key it was under.
    parent: PageId,
    node: NodeId,
    key: ItemKey,
    /// The page's type, which names its `Restorable::restore`.
    page_type: TypeId,
    /// What the page kept (`Restorable::save`).
    saved: serde_json::Value,
}

/// What focus `Program::drop_focus_with_children` takes from a page.
#[derive(Clone, Copy)]
enum FocusToDrop {
    /// Any node's: a page that leaves, a child page taken out of its box,
    /// or one whose box is no longer drawn.
    Any,
    /// A field's, with its caret: a page that another page opens over,
    /// or a field that a layer's dialog shows over.
    ///
    /// A button keeps its focus: a tap parks focus on the button tapped,
    /// and keys go on from the button that opened a dialog when the
    /// dialog leaves. Blurring it would cost 364 instructions at each
    /// page a button opens (0.28 % of opening the perf suite's controls
    /// page).
    Caret,
}

/// One page on its way in or out, for as long as the slot of its
/// `page_transition` for that way plays.
#[derive(Clone, Copy, Debug)]
struct PageOnItsWay {
    page: PageId,
    way: Way,
    slot: PageSlot,
    /// Page that took this page's place (`replace`). This page is drawn
    /// under that one, and is off screen once that one is in place.
    ///
    /// Needed for a page whose `forward_exit` is empty or shorter than
    /// the other's `forward_enter`: else the page under both would
    /// show through the one that comes in.
    stays_under: Option<PageId>,
}

/// Page that comes onto screen once another page's exit is over: that
/// page's slot says `wait_for_completion=true`.
///
/// Until then page is not drawn: it would show at rest over the page
/// that exits.
#[derive(Clone, Copy, Debug)]
struct WaitingEnter {
    page: PageId,
    way: Way,
    slot: PageSlot,
    /// Page whose exit it waits for.
    exiting: PageId,
}

/// Two pages whose shared items fly from one to the other
/// (`page_shared_as=`): page `exiting` holds its items lit until page
/// `entering` has started its own, then they fly to where those rest.
#[derive(Clone, Copy, Debug)]
struct SharedFlight {
    entering: PageId,
    /// Slot of `entering` that holds `each page_shared_item { fly }`.
    slot: PageSlot,
    exiting: PageId,
    /// True once the items of `exiting` fly.
    is_out_started: bool,
}

/// A scroller that the mouse's middle button drags.
#[derive(Clone, Copy, Debug)]
struct MiddleDrag {
    page: PageId,
    node: NodeId,
    /// Where the mouse was at its last move, in epx.
    at: PointEpx,
}

/// The Surface that has the mouse, while it has it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CapturedBy {
    page: PageId,
    surface: NodeId,
    /// Where the mouse was when it was captured, in epx: every sample
    /// of a captured mouse says this place.
    at: PointEpx,
}

/// A program's pages, run with no window and no GPU.
///
/// Needed so same pages run in a window (`start`), in a test and under an
/// AI agent: touch goes in as numbers, what pages show is read back from
/// `ui`.
///
/// Holds program-wide state (`A`), back stack, cached pages, pages on
/// their way in or out. Positions and sizes in epx.
pub struct Program<A = ()> {
    /// Behind a pointer so a `Program` is the same bytes whatever its
    /// state is.
    ///
    /// Needed by the cargo feature `live`: TurboDot, compiled before the
    /// project's state had its fields, runs the program with a state type
    /// of its own (`live::LiveApp`).
    app: Box<A>,
    /// Which language pages show, app's function that gives a
    /// language's texts, and the scripts that have a font.
    languages: Own<Languages>,
    pub(crate) assets: Own<UiAssets>,
    pub(crate) platform: Own<PagePlatform>,
    /// Every live page with its frame, in draw order.
    pub(crate) stack: Own<PageStack>,
    /// Every live page's struct, by its id in `stack`.
    pub(crate) objects: Own<Vec<Option<Box<dyn PageObject<A>>>>>,
    /// Pages, size and mouse of the window whose turn it is: the one a call
    /// into the program is for.
    pub(crate) window: WindowPages,
    /// The program's other windows: each waits here for its turn.
    windows: Windows,
    /// A row or a tab the person drags as a pane (`Host::drag_as_pane`).
    pane_drag: Option<Box<pane_drag::PaneDrag>>,
    /// Cached pages: alive, not drawn, waiting for next open.
    cached: Vec<PageId>,
    /// True once page's `KIND` was checked against its picture, by page's
    /// id in `stack`.
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    is_kind_checked: Vec<bool>,
    /// True once page's nodes played their `on:show` for page's first
    /// show, by page's id in `stack`. False for page made ahead of its
    /// first open, until that open.
    has_played_entrances: Vec<bool>,
    nav: Own<Nav<A>>,
    reload: Own<Reloader>,
    /// What the program was started with. A change of the project's code writes
    /// over it, in its place (`take_build`).
    #[cfg(feature = "live")]
    built: &'static Built,
    /// The build's tables: a reloader made later (`follow_page_files_in`)
    /// compiles pages against them.
    tables: &'static BuildTables<'static>,
    /// Folder the pages' files were in at build (`follow_page_files`).
    built_folder: &'static str,
    /// The folder pages follow their files in; None: they follow none.
    page_folder: Option<PathBuf>,
    /// What wakes the loop at a save (`on_page_file_saved`), kept for a
    /// reloader made later.
    page_file_wake: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The font of arrows and signs was added (`add_symbol_font`).
    has_symbol_font: bool,
    /// Keys of freed pages' textures (`PageUi::set_picture_texture`):
    /// renderer lets go of them at next GPU frame.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pictures_to_release: Vec<ImageKey>,
    /// By page's id in `stack`: page it is a child page of and that page's
    /// node (`Nav::set_child_page`). `None`: page of the back stack, or cached.
    /// For page kept off screen: its keeping page and `NO_NODE`, so
    /// `frame_pages` lays it out neither for the window nor in a node.
    pub(crate) parent_of: Vec<Option<(PageId, NodeId)>>,
    /// Child pages in the order set: child page of a child
    /// page comes after it.
    child_order: Vec<PageId>,
    /// By page's id: the key its box keeps it under
    /// (`Nav::show_child_page`). `None`, or a list shorter than the id:
    /// no such page. This list and the two after it are as long as the
    /// highest page that ever needed them (`slot_of`, `is_set`): a
    /// program that keeps no page allocates none.
    kept_key: Vec<Option<ItemKey>>,
    /// By page's id: true for a page its box keeps asleep: the box
    /// shows another page. Out of draw order with its child pages, and
    /// not laid out.
    pub(crate) is_asleep: Vec<bool>,
    /// By page's id: the page it was opened over in its box
    /// (`open_inside`). `None`, or a list shorter than the id: it was opened
    /// in no box.
    opened_over: Vec<Option<PageId>>,
    /// By page's id: true for a page in a box that is not the one the box
    /// shows: another was opened over it, or it is on its way out. It may
    /// be drawn still, under or over the other.
    is_passed: Vec<bool>,
    /// Pages opened in a box, or shown there again, that have not heard
    /// `arrived`.
    to_arrive: Vec<PageId>,
    /// By page's id: true for a child page whose box was not drawn at
    /// its parent page's last frame (gone, hidden, or under such a box).
    /// It stays laid out, and gets no `frame` call.
    is_box_hidden: Vec<bool>,
    /// How many pages are asleep or in a box that is not drawn.
    ///
    /// Needed so a program with none pays one compare a frame for them.
    sleeper_count: u32,
    /// What the program saved of pages asleep that it freed when memory
    /// was short (`free_pages_asleep`), until their box shows them again.
    saved_asleep: Vec<SavedAsleep>,
    /// Keys of freed pages' code-made pictures: renderer lets go of
    /// their textures at next GPU frame.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    code_pictures_to_release: Vec<ImageKey>,
    /// Decodes and uploads pictures the drawn pages name.
    #[cfg(feature = "gpu")]
    pictures: Own<crate::pictures::PictureLoader>,
    /// The pictures of texts a GPU frame draws (`TextPictures::
    /// frame_gpu`), kept for its memory.
    #[cfg(feature = "gpu")]
    text_pictures_drawn: Vec<ImageKey>,
    /// By page's id in `stack`: how far warming of a page marked
    /// `Page::HINT_PRELOAD` got (`warm_piece`).
    #[cfg(feature = "gpu")]
    warming: Vec<PageWarming>,
    /// True from a page's free until next GPU frame, which then frees
    /// the `release=unused` pictures no live page names. A layout after
    /// which a page's code no longer writes such a picture sets it too
    /// (`PICTURE_LET_GO`).
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    has_freed_a_page: bool,
    /// `Built::has_depth_surface` of the build program started from.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    has_depth_surface: bool,
    /// `Built::edit_bar` of the build program started from.
    edit_bar_page: EditBarPage,
    /// Draw commands of what is drawn off its laid-out place (a child
    /// page in a box that moves, a page's own pictures under a root
    /// that moves), moved to where they are now. Filled and read within
    /// one `for_each_list` call.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    posed: Own<RefCell<Vec<Draw>>>,
    /// Pages kept off screen, in the order kept (`Nav::keep_off_screen`).
    /// None of them is in draw order or on the back stack.
    kept_off_screen: Vec<KeptOffScreen>,
    /// By page's id in `stack`: signals of other pages, kept until page
    /// hears them (`Host::emit`): its child pages', and the backdrop
    /// page's while it is on top of the backdrop. `None`, or past the
    /// end: page's file wires no signal of another page.
    signals_to_hear: Own<Vec<Option<SignalsToHear>>>,
    /// Types of page that come back after the OS ended the program
    /// (`restorable`), in the order listed.
    restorers: Own<Vec<Restorer<A>>>,
    /// Pages' asks of the device, and the page that waits for a photo
    /// (`Host::platform`).
    platform_asks: Own<PlatformAsks>,
    /// What pages asked to hear and the host has not taken yet, and the
    /// music that plays (`Host::sound`).
    sound_asks: Own<SoundAsks>,
    /// What pages asked about the disk (`Host::files`).
    files_asks: Own<FilesAsks>,
    /// The program's versions (`Host::updates`).
    updates: Own<UpdatesState>,
    /// What pages asked of load groups (`Host::assets`).
    group_asks: Own<GroupAsks>,
    /// Device, screen and clock, as every call into a page and into
    /// state reads them (`host.device`: `DeviceRef::screen`,
    /// `DeviceRef::now_secs`).
    pub(crate) facts: Own<ProgramFacts>,
    /// True once host set the clock (`set_now_secs`): `frame` then
    /// leaves it alone.
    is_clock_from_host: bool,
}

/// Takes off `renderer` the pictures `page_ui`'s code took off their
/// Surfaces since the last GPU frame (`PageUi::clear_picture`).
///
/// Needed because the renderer holds each picture too: a texture a page
/// let go of stays on the GPU until its place there is emptied.
///
/// Out of line: a frame in which no page took a picture off does not
/// run it.
/// The program's own parts (`Own`) are dropped by compiled TurboDot. What is
/// left for the project to drop is its state, and a few lists of numbers.
#[cfg(feature = "live")]
impl<A> Drop for Program<A> {
    fn drop(&mut self) {
        crate::live::drop_own_parts(self);
    }
}

#[cfg(feature = "gpu")]
#[cold]
#[inline(never)]
fn release_cleared_pictures(page_ui: &mut PageUi, renderer: &mut gogo_wgpu::UiRenderer, device: &wgpu::Device) {
    for key in page_ui.cleared_pictures.0.drain(..) {
        renderer.release_image(device, key);
    }
    for key in page_ui.cleared_pictures.1.drain(..) {
        let external: gogo_wgpu::ExternalImage = renderer.external_image(key);
        renderer.release_external_image(device, external);
    }
}

impl<A: App> Program<A> {
    /// Program that opens on `first`. `built`: `&ui::BUILT`. `app`:
    /// program-wide state, every page's `Host::app`.
    ///
    /// Returns why pages cannot show: no page names a font.
    pub fn new<P: IntoPage<A, Kind>, Kind>(built: &'static Built, app: A, first: P) -> Result<Program<A>, String> {
        Program::with_made_app(built, |_| app, first)
    }

    /// As `new`, for state that keeps a `Waker`. `make_app`: gets this
    /// program's waker, returns state.
    ///
    /// Needed because first page opens before `new` returns, and what it
    /// starts (a thread, a program inside) takes state's waker at once.
    /// State made before its program has no waker of that program to give:
    /// news of such a thread shows only at next move of mouse.
    ///
    /// Returns as `new`.
    pub fn new_with_waker<P: IntoPage<A, Kind>, Kind>(built: &'static Built, make_app: impl FnOnce(Waker) -> A, first: P) -> Result<Program<A>, String> {
        Program::with_made_app(built, make_app, first)
    }

    /// `new`, then `follow_page_files`, in one call.
    ///
    /// Needed because a project made from a template calls it, and the
    /// templates build with the published crates: they move to
    /// `follow_page_files` once a published version has it
    /// (docs/todo-waker.md/WK3).
    #[deprecated(note = "write `Program::new(..)`, then `program.follow_page_files()`")]
    pub fn following_page_files<P: IntoPage<A, Kind>, Kind>(built: &'static Built, app: A, first: P) -> Result<Program<A>, String> {
        let mut program: Program<A> = Program::new(built, app, first)?;
        program.follow_page_files();
        Ok(program)
    }

    fn with_made_app<P: IntoPage<A, Kind>, Kind>(built: &'static Built, make_app: impl FnOnce(Waker) -> A, first: P) -> Result<Program<A>, String> {
        if built.fonts.is_empty() {
            return Err("no page names a font, so no text can be drawn: write `theme { font = \"res://assets/<file>.ttf\" }` in a page".to_string());
        }
        let waker: Waker = Waker::with_no_loop();
        let (app, first): (Box<A>, Box<dyn PageObject<A>>) = (Box::new(make_app(waker.clone())), first.into_page_object().0);
        #[cfg(feature = "live")]
        return Ok(crate::live::program_on(built, app, first, waker));
        #[cfg(not(feature = "live"))]
        Ok(Program::on_first_page(built, app, first, waker))
    }

    /// Program that shows `first`. `built` names a font. `waker`: the one
    /// `app` may keep, and this program's from here on.
    ///
    /// Needed apart from `with_made_app`, which has the page as its own
    /// type: this is compiled once a state type, however many pages open
    /// programs.
    pub(crate) fn on_first_page(built: &'static Built, app: Box<A>, first: Box<dyn PageObject<A>>, waker: Waker) -> Program<A> {
        let mut images: crate::pages::ImageTable = crate::pictures::image_table(built.tables, built.release_unused);
        images.set_loads(&built.loads);
        #[cfg(feature = "live")]
        images.leave_room();
        let assets: UiAssets = UiAssets::new(TextEngine::new(built.fonts.iter().copied()), images);
        let platform: PagePlatform = PagePlatform::new(EdgesEpx::ZERO, Orientation::from_view(SizeEpx::new(1.0, 1.0)), ScreenClass::from_view(SizeEpx::new(1.0, 1.0)), None);
        let mut program: Program<A> = Program { app, languages: own(Languages::default()), assets: own(assets), platform: own(platform), stack: own(PageStack::new()), objects: own(Vec::new()), window: WindowPages::new(), windows: Windows::default(), pane_drag: None, cached: Vec::new(), is_kind_checked: Vec::new(), has_played_entrances: Vec::new(), nav: own(Nav::new()), reload: own(Reloader::off()),
            #[cfg(feature = "live")]
            built,
            tables: built.tables, built_folder: built.folder, page_folder: None, page_file_wake: None, has_symbol_font: false,
            pictures_to_release: Vec::new(),
            code_pictures_to_release: Vec::new(),
            parent_of: Vec::new(),
            child_order: Vec::new(),
            kept_key: Vec::new(),
            is_asleep: Vec::new(),
            opened_over: Vec::new(),
            is_passed: Vec::new(),
            to_arrive: Vec::new(),
            is_box_hidden: Vec::new(),
            sleeper_count: 0,
            saved_asleep: Vec::new(),
            #[cfg(feature = "gpu")]
            pictures: own(crate::pictures::PictureLoader::default()),
            #[cfg(feature = "gpu")]
            text_pictures_drawn: Vec::new(),
            #[cfg(feature = "gpu")]
            warming: Vec::new(),
            has_freed_a_page: false,
            // A page of live code may get a world while the program runs, and
            // the renderer is made once.
            has_depth_surface: built.has_depth_surface || cfg!(feature = "live"),
            edit_bar_page: built.edit_bar,
            posed: own(RefCell::new(Vec::new())),
            kept_off_screen: Vec::new(),
            signals_to_hear: own(Vec::new()),
            restorers: own(Vec::new()),
            platform_asks: own(PlatformAsks::default()),
            sound_asks: own(SoundAsks::default()),
            files_asks: own(FilesAsks::default()),
            updates: own(UpdatesState::default()),
            group_asks: own(GroupAsks::default()),
            facts: own(ProgramFacts::new(waker)),
            is_clock_from_host: false,
        };
        program.open(first, Arrival::Plays, None, None);
        program.carry_out_requests();
        program
    }

    /// Program-wide state.
    pub fn app(&self) -> &A {
        &self.app
    }

    /// Program-wide state, to change from outside a page.
    pub fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }

    /// Device whose facts pages read: `host.device`.
    pub fn device(&self) -> &dyn DeviceFacts {
        self.facts.device.as_deref().unwrap_or(&NO_DEVICE)
    }

    /// Pages read `device` from here on (`host.device`).
    ///
    /// Needed by a test of a page that reads the device (the day in a
    /// name, a phone's language): it hands fixed facts
    /// (`FixedDeviceFacts`). The loop hands its own device (`Loop::new`);
    /// until either, a program has `FixedDeviceFacts::DEFAULT`.
    ///
    /// Pages that follow the device's language show the new device's
    /// from next frame.
    pub fn set_device(&mut self, device: Arc<dyn DeviceFacts>) {
        self.facts.device = Some(device);
        self.languages.is_stale = true;
        self.follow_os_motion();
    }

    /// Says which motion the program plays, now: page transitions and
    /// every other anim, each on, off or as the device's OS asks
    /// (`MotionSettings`). Every page made later plays the same. As
    /// `Nav::set_motion_settings`, from outside a page.
    ///
    /// Needed at start for an app that saved the person's choice with
    /// its settings: the engine keeps none between runs.
    pub fn set_motion_settings(&mut self, settings: MotionSettings) {
        door!(self.set_motion_settings_body(settings: MotionSettings))
    }

    fn set_motion_settings_body(&mut self, settings: MotionSettings) {
        if self.nav.motion_settings == settings {
            return;
        }
        self.nav.motion_settings = settings;
        self.show_motion();
    }

    /// Which motion the program plays (`set_motion_settings`).
    pub fn motion_settings(&self) -> MotionSettings {
        self.nav.motion_settings
    }

    /// Shows how the program's windows are painted (`DebugPainting`), from the
    /// next frame on. As `Nav::set_debug_painting`, from outside a page.
    pub fn set_debug_painting(&mut self, painting: crate::DebugPainting) {
        self.nav.debug_painting = painting;
    }

    /// How the program's windows are painted (`set_debug_painting`).
    pub fn debug_painting(&self) -> crate::DebugPainting {
        self.nav.debug_painting
    }

    /// Turns two numbers of every `page_transition` block the program
    /// plays, on top of what the blocks write, now: how far apart the
    /// items start, and how wide the camera sees a box that turns. Every
    /// page made later plays the same. As
    /// `Nav::set_page_transition_tuning`, from outside a page.
    pub fn set_page_transition_tuning(&mut self, tuning: crate::PageTransitionTuning) {
        door!(self.set_page_transition_tuning_body(tuning: crate::PageTransitionTuning))
    }

    fn set_page_transition_tuning_body(&mut self, tuning: crate::PageTransitionTuning) {
        self.nav.page_transition_tuning = tuning;
        for (_, page_ui) in self.stack.iter_mut() {
            page_ui.runtime.set_page_transition_tuning(tuning);
        }
    }

    /// The tuning the program plays its page transitions with
    /// (`set_page_transition_tuning`).
    pub fn page_transition_tuning(&self) -> crate::PageTransitionTuning {
        self.nav.page_transition_tuning
    }

    /// Reads what the device's OS asks of motion, and tells every page
    /// when it is not what the program read last.
    fn follow_os_motion(&mut self) {
        let os_motion: OsMotion = self.device().os_motion();
        if self.facts.os_motion != os_motion {
            self.facts.os_motion = os_motion;
            self.show_motion();
        }
    }

    /// Tells every live page which motion the program plays.
    ///
    /// Needed at once, not at a page's next frame: a page another one
    /// covers has no frame, and plays a slot of its `page_transition`
    /// the moment that one leaves.
    fn show_motion(&mut self) {
        let (settings, os_motion): (MotionSettings, OsMotion) = (self.nav.motion_settings, self.facts.os_motion);
        for (_, page_ui) in self.stack.iter_mut() {
            page_ui.runtime.set_motion(&page_ui.page, settings, os_motion);
        }
    }

    /// Hands program the app's languages. `translations`: gives the
    /// texts of the language with that tag (`de`, `pt-BR`, as a device
    /// says its own), or `None` for a language app has none for.
    /// `files_language`: tag of the language the pages' files are
    /// written in (`en`).
    ///
    /// Needed once, at start, for `host.language.set` and for pages that
    /// follow the device's language: engine then loads a language's
    /// font and texts itself, and tells every live page
    /// (`Page::language_changed`).
    ///
    /// Which texts serve a tag is `translations`' own rule (`pt-BR`
    /// before `pt`, a file left out). It runs at a switch only, and not
    /// for the tag pages show already.
    ///
    /// Pages show the language asked for, else the device's, from next
    /// frame, or from `set_language` when that comes first.
    pub fn set_translations(&mut self, files_language: &str, translations: impl Fn(&str) -> Option<Locale> + 'static) {
        self.languages.translations = Some(Box::new(translations));
        self.languages.files_language = files_language.to_string();
        self.languages.carried_out = None;
        self.languages.is_stale = true;
    }

    /// Switches every page to the language `tag`, now. `None`: the
    /// device's language. As `Language::set`, from outside a page.
    ///
    /// Needed at start for a pick the app saved with its settings:
    /// engine keeps none between runs.
    pub fn set_language(&mut self, tag: Option<&str>) {
        door!(self.set_language_body(tag: Option<&str>))
    }

    fn set_language_body(&mut self, tag: Option<&str>) {
        self.languages.pick.picked = tag.map(str::to_string);
        self.follow_language();
        self.carry_out_requests();
    }

    /// Shows every page in the theme variant `variant`, now: `"dark"`
    /// shows what each file's `theme dark { … }` writes (its colors, its
    /// text theme), `""` the files' defaults. Every page made later starts
    /// in it. As `Nav::set_theme_variant`, from outside a page.
    ///
    /// Needed at start for an app that saved its dark mode with its
    /// settings, or follows the device's. A page that picked its own
    /// (`PageUi::set_theme_variant`) keeps it.
    pub fn set_theme_variant(&mut self, variant: &str) {
        door!(self.set_theme_variant_body(variant: &str))
    }

    fn set_theme_variant_body(&mut self, variant: &str) {
        if self.nav.theme_variant == variant {
            return;
        }
        self.nav.theme_variant.clear();
        self.nav.theme_variant.push_str(variant);
        for (_, page_ui) in self.stack.iter_mut() {
            if !page_ui.has_own_theme_variant {
                page_ui.runtime.set_theme_variant(&page_ui.page, variant);
            }
        }
    }

    /// Theme variant every page shows (`set_theme_variant`), `""` for the
    /// files' defaults.
    pub fn theme_variant(&self) -> &str {
        &self.nav.theme_variant
    }

    /// Shows every page in the accent `color`, now: all that says `accent` in
    /// the pages' files, and gogo's own switches, sliders and marks. `None`
    /// goes back to the color each file says. Every page made later starts in
    /// it. As `Nav::set_accent`, from outside a page.
    ///
    /// Needed at start for an app that saved the person's pick with its
    /// settings, or follows the OS's. A page that picked its own
    /// (`PageUi::set_accent`) keeps it.
    pub fn set_accent(&mut self, color: impl Into<Option<Color_Straight_Srgb_4xU8_RGBA>>) {
        let color: Option<Color_Straight_Srgb_4xU8_RGBA> = color.into();
        door!(self.set_accent_body(color: Option<Color_Straight_Srgb_4xU8_RGBA>))
    }

    fn set_accent_body(&mut self, color: Option<Color_Straight_Srgb_4xU8_RGBA>) {
        if self.nav.accent == color {
            return;
        }
        self.nav.accent = color;
        for (_, page_ui) in self.stack.iter_mut() {
            if !page_ui.has_own_accent {
                page_ui.runtime.set_accent(&mut page_ui.page, color);
            }
        }
    }

    /// Accent every page shows (`set_accent`), `None` for the files' own.
    pub fn accent(&self) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        self.nav.accent
    }

    /// Language last asked for (`Language::set`, `set_language`).
    /// `None`: none, pages follow the device's language.
    pub fn language(&self) -> Option<&str> {
        self.languages.pick.picked.as_deref()
    }

    /// Tag of the language pages show. `None`: texts as the pages' files
    /// have them.
    pub fn shown_language(&self) -> Option<&str> {
        self.languages.pick.shown.as_deref()
    }

    /// As `Fonts::load_script_font`, from outside a page.
    pub fn load_script_font(&mut self, id: &str, may_scan: bool) -> ScriptFont {
        self.languages.script_fonts.load(&mut self.assets.text.borrow_mut(), id, may_scan)
    }

    /// Shows the language asked for, else the device's: its script's
    /// font first, then its texts, then every live page is told. Same
    /// tag as last time: nothing.
    ///
    /// Needed in this order: a layout in the new language before its
    /// font is loaded draws boxes.
    ///
    /// The script's font may read every font of the device (hundreds of
    /// ms on a phone) when its known file is not there: every text of
    /// every page would be boxes without it.
    fn follow_language(&mut self) {
        self.languages.is_stale = false;
        let Some(translations) = self.languages.translations.as_ref() else { return };
        let tag: Option<String> = self.languages.pick.picked.clone().or_else(|| self.device().system_language());
        if self.languages.carried_out.as_ref() == Some(&tag) {
            return;
        }
        let texts: Option<Locale> = tag.as_deref().and_then(|tag| call_project(None, || translations(tag)));
        match (texts, tag.as_deref()) {
            (Some(texts), Some(tag)) => {
                #[cfg(feature = "gpu")]
                let start: std::time::Instant = std::time::Instant::now();
                let font: ScriptFont = self.languages.script_fonts.load(&mut self.assets.text.borrow_mut(), tag, true);
                #[cfg(feature = "gpu")]
                let font_ms: f64 = start.elapsed().as_secs_f64() * 1000.0;
                // Before pages are told: a page reads the new tag in its
                // `language_changed` (`host.language.shown()`).
                self.languages.pick.shown = Some(tag.to_string());
                self.show_locale(Some(Arc::new(texts)), tag);
                #[cfg(feature = "gpu")]
                log::info!("TURBODOT_LANGUAGE {tag}: font {font:?} in {font_ms:.2} ms, pages switched in {:.2} ms", start.elapsed().as_secs_f64() * 1000.0 - font_ms);
                let _ = font;
            }
            _ => {
                #[cfg(feature = "gpu")]
                if let Some(tag) = tag.as_deref() {
                    log::info!("TURBODOT_LANGUAGE {tag}: the app has no texts for it, pages show their files' texts");
                }
                self.languages.pick.shown = None;
                let files_language: String = std::mem::take(&mut self.languages.files_language);
                self.show_locale(None, &files_language);
                self.languages.files_language = files_language;
            }
        }
        self.languages.carried_out = Some(tag);
    }

    /// Hands every page `locale` and the text engine `bcp47`
    /// (`set_locale`), and tells every live page when the texts are
    /// other ones (`Page::language_changed`).
    fn show_locale(&mut self, locale: Option<Arc<Locale>>, bcp47: &str) {
        let is_same: bool = is_same_locale(&self.platform.locale, &locale);
        self.assets.set_locale(locale.clone(), bcp47);
        self.platform.locale = locale;
        if is_same {
            return;
        }
        for index in 0..self.objects.len() {
            let id: PageId = PageId::from_index(index);
            if self.objects[index].is_none() || !self.stack.contains(id) {
                continue;
            }
            // Page's nodes get the texts before its code hears of them:
            // what code reads there is in the new language.
            self.stack.get_mut(id).runtime.set_locale(self.platform.locale.clone());
            self.call(id, |page, host| page.language_changed(host));
        }
    }

    /// Program's text engine and picture table.
    ///
    /// Needed by a host that lays out pages of its own beside the
    /// program's (`turbodot::pages`): one renderer draws both, so both
    /// measure text with one engine and name pictures by one table.
    pub fn assets(&self) -> &UiAssets {
        &self.assets
    }

    /// As `assets`, to add a font or a picture's key from outside a
    /// page.
    pub fn assets_mut(&mut self) -> &mut UiAssets {
        &mut self.assets
    }

    /// Program-wide state and `assets_mut`, both in one call.
    ///
    /// Needed by host code that names or uploads a picture from something
    /// program-wide state holds: `app_mut` and `assets_mut` each borrow
    /// whole program, so one call cannot use both.
    pub fn app_and_assets_mut(&mut self) -> (&mut A, &mut UiAssets) {
        (&mut *self.app, &mut self.assets)
    }

    /// Format of the depth buffer every frame of program has: `Some` for
    /// a program with a `Surface draw=gpu, depth=true` in any page,
    /// `None` for every other program, which makes no depth buffer.
    ///
    /// Needed by a host that draws program's pages in a pass of its own:
    /// it makes its renderer with this format (`UiRenderer::new`) and
    /// gives its pass a depth buffer of it, cleared to 1.0.
    #[cfg(feature = "gpu")]
    pub fn depth_format(&self) -> Option<wgpu::TextureFormat> {
        self.has_depth_surface.then_some(crate::gpu::DEPTH_FORMAT)
    }

    /// gogo's edit bar as program's build compiled it.
    ///
    /// Needed by a host that shows the bar over a field's long-press raise
    /// (`edit_bar_raised`): the bar's labels then follow program's
    /// language.
    pub fn edit_bar_page(&self) -> EditBarPage {
        self.edit_bar_page
    }

    /// Page on screen: its nodes, texts, rows, rectangles.
    pub fn ui(&self) -> &PageUi {
        self.stack.get(self.top())
    }

    /// Page on screen, to write into from outside a page.
    pub fn ui_mut(&mut self) -> &mut PageUi {
        let top: PageId = self.top();
        self.stack.get_mut(top)
    }

    /// Switches every page of the program that declares the arrangement
    /// `name` to it, layers included.
    ///
    /// Needed for a flip asked from outside the pages by the
    /// arrangement's name: a dev run's picture of a page in one of its
    /// arrangements, where no code of the page runs.
    ///
    /// Returns whether any page declares it.
    pub fn go_arrangement(&mut self, name: &str) -> bool {
        self.stack.go(name)
    }

    /// Calls `call` now with the live page whose struct is a `P`, as
    /// `Host::with_page` from a page does. Allocates nothing.
    ///
    /// Needed for what comes from outside the pages: a host that got a
    /// file has a layer say so.
    ///
    /// Of several live pages of that type, the one on the back stack is
    /// called, topmost first (`page_of_type`). The backdrop page alone:
    /// `with_backdrop`.
    ///
    /// Returns false when no such page is alive: `call` did not run.
    pub fn with_page<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.page_of_type(TypeId::of::<P>()) else { return false };
        self.call_page_as(id, call)
    }

    /// Calls `call` now with child page in box `node` of page on screen,
    /// when its struct is a `P`, as `Host::with_child_page` from a page
    /// does. Allocates nothing.
    ///
    /// Returns false when `call` did not run: the box holds no child
    /// page, or one that is not a `P`.
    pub fn with_child_page<P: 'static>(&mut self, node: impl NodeName, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.child_at(self.top(), node.node()) else { return false };
        self.call_page_as(id, call)
    }

    /// Calls `call` now with the backdrop page (`set_backdrop`), when
    /// its struct is a `P`, as `Host::with_backdrop` from a page does.
    /// Allocates nothing.
    ///
    /// Needed apart from `with_page`: a program may show the type of
    /// its backdrop page a second time (a child page with another
    /// picture), and `with_page` reaches one page of a type.
    ///
    /// Returns false when `call` did not run: the program has no
    /// backdrop page, or one that is not a `P`.
    pub fn with_backdrop<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.window.backdrop else { return false };
        self.call_page_as(id, call)
    }

    /// Calls `call` with page `id` when its struct is a `P`, then does
    /// what that page asked for.
    ///
    /// Returns false when page's struct is no `P`: `call` did not run.
    fn call_page_as<P: 'static>(&mut self, id: PageId, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        // The page's type is the project's own: `door!` can't name it.
        #[cfg(feature = "live")]
        return crate::live::call_page_from_program(self, id, call);
        #[cfg(not(feature = "live"))]
        self.call_object(id, crate::page::call_as(call))
    }

    /// Calls `call` with live page `id`, then does what that page asked for.
    ///
    /// Returns what `call` did: false when the page is not of the type it is
    /// for.
    pub(crate) fn call_object(&mut self, id: PageId, call: impl FnOnce(&mut dyn PageObject<A>, &mut Host<'_, A>) -> bool) -> bool {
        let did_run: bool = self.call(id, call);
        self.carry_out_requests();
        did_run
    }

    /// Adds `page` as a layer above every page, as `Nav::add_layer` from
    /// a page does.
    pub fn add_layer<P: IntoPage<A, Kind>, Kind>(&mut self, page: P) {
        self.carry_out(Request::Layer { page: page.into_page_object().0, asker: None });
    }

    /// Layer whose struct is a `P`: its nodes, texts, rectangles.
    pub fn layer_ui<P: 'static>(&self) -> Option<&PageUi> {
        self.layer_of::<P>().map(|id| self.stack.get(id))
    }

    /// Struct of the layer that is a `P`.
    pub fn layer<P: 'static>(&self) -> Option<&P> {
        self.objects[self.layer_of::<P>()?.index()].as_ref()?.page().downcast_ref::<P>()
    }

    fn layer_of<P: 'static>(&self) -> Option<PageId> {
        self.window.layers.iter().copied().find(|id| self.page_type(*id) == Some(TypeId::of::<P>()))
    }

    /// Makes `page` the program's backdrop page, as `Nav::set_backdrop`
    /// from a page does.
    pub fn set_backdrop<P: IntoPage<A, Kind>, Kind>(&mut self, page: P) {
        self.carry_out(Request::Backdrop { page: page.into_page_object().0, asker: None });
    }

    /// Backdrop page when its struct is a `P`: its nodes, texts,
    /// rectangles.
    pub fn backdrop_ui<P: 'static>(&self) -> Option<&PageUi> {
        self.backdrop_of::<P>().map(|id| self.stack.get(id))
    }

    /// Struct of the backdrop page when it is a `P`.
    pub fn backdrop<P: 'static>(&self) -> Option<&P> {
        self.objects[self.backdrop_of::<P>()?.index()].as_ref()?.page().downcast_ref::<P>()
    }

    fn backdrop_of<P: 'static>(&self) -> Option<PageId> {
        self.window.backdrop.filter(|id| self.page_type(*id) == Some(TypeId::of::<P>()))
    }

    /// Child page in box `node` of page on screen (`Nav::set_child_page`): its
    /// nodes, texts, rectangles. `None`: the box holds no child page.
    pub fn child_page_ui(&self, node: impl NodeName) -> Option<&PageUi> {
        let node: NodeId = node.node();
        self.child_at(self.top(), node).map(|id| self.stack.get(id))
    }

    /// Child page at the end of `path`, which starts at page on screen: each
    /// node is a box of the page before it. `None`: one of the boxes holds
    /// no child page.
    ///
    /// Needed so a test reads a page inside a child page: a file's page in a
    /// pane of a project's page under the tabs.
    pub fn child_page_ui_in(&self, path: &[NodeId]) -> Option<&PageUi> {
        path.iter().try_fold(self.top(), |page, node| self.child_at(page, *node)).map(|id| self.stack.get(id))
    }

    /// Struct of child page in box `node` of page on screen. `None`:
    /// the box holds no child page, or one that is not a `P`.
    pub fn child_page<P: 'static>(&self, node: impl NodeName) -> Option<&P> {
        let node: NodeId = node.node();
        let id: PageId = self.child_at(self.top(), node)?;
        self.objects[id.index()].as_ref()?.page().downcast_ref::<P>()
    }

    /// True when a live page whose struct is a `P` is drawn this frame:
    /// on screen, on its way, or under an overlay. False while a page above
    /// it covers the screen, and for a cached page.
    ///
    /// Needed by a check that a covered page costs no drawing.
    pub fn is_drawn<P: 'static>(&self) -> bool {
        self.stack.order.iter().any(|id| self.page_type(*id) == Some(TypeId::of::<P>()))
    }

    /// Count of live pages: on the back stack, child pages, kept
    /// off screen, cached, layers.
    ///
    /// Needed by a check that a page was freed, with the child pages of
    /// it.
    pub fn live_page_count(&self) -> usize {
        self.stack.iter().count()
    }

    /// Struct of page on screen, `None` when that page is not a `P`.
    ///
    /// Needed so a test reads what a page holds after a touch.
    pub fn page<P: 'static>(&self) -> Option<&P> {
        self.objects[self.top().index()].as_ref().and_then(|object| object.page().downcast_ref::<P>())
    }

    /// Count of pages on back stack. 1 = first page alone.
    pub fn depth(&self) -> usize {
        self.window.back_stack.len()
    }

    /// Count of cached pages waiting for next open.
    pub fn cached_page_count(&self) -> usize {
        self.cached.len()
    }

    /// Count of pages drawn: page on screen, plus a page on its way out
    /// or the page under one on its way. Child page counts
    /// with it, not on its own. Layers and backdrop page do not count.
    pub fn drawn_page_count(&self) -> usize {
        self.stack.order.iter().filter(|id| self.parent_of[id.index()].is_none() && !self.window.layers.contains(id) && self.window.backdrop != Some(**id)).count()
    }

    /// True while a page is on its way in or out: a slot of its
    /// `page_transition` plays, or waits for another page's exit.
    pub fn is_page_arriving_or_leaving(&self) -> bool {
        !self.window.on_their_way.is_empty() || !self.window.waiting_to_enter.is_empty()
    }

    /// True while a fullscreen page hides what is under the program's
    /// pages: one in place, one that another page opens over, or one
    /// that comes back as that page leaves. False while the topmost
    /// such page is on its way in: what is under it shows through.
    /// False too while a page drawn on the backdrop leaves and the page
    /// under it comes back: the leaving page keeps what it showed.
    ///
    /// Needed by host that draws under the program (a painting): it
    /// skips that drawing while this says true.
    ///
    /// First page counts by its `KIND` like any page: see-through
    /// first page says `PageKind::Overlay`.
    ///
    /// False too while a page drawn on the backdrop (its file says
    /// `backdrop`) is above that fullscreen page: backdrop shows, and
    /// so does what a host draws under the program.
    pub fn covers_screen(&self) -> bool {
        door!(&self.covers_screen_body() -> bool)
    }

    fn covers_screen_body(&self) -> bool {
        let topmost_hiding: Option<usize> = self.topmost_hiding_backdrop();
        topmost_hiding.is_some() && topmost_hiding > self.topmost_on_backdrop()
    }

    /// Frees every cached page. Next open makes it again.
    ///
    /// Needed when OS says memory is short. Pages on back stack stay:
    /// user would return to an empty screen.
    pub fn free_cached_pages(&mut self) {
        for id in std::mem::take(&mut self.cached) {
            self.free(id);
        }
    }

    /// Frees cached page whose struct is a `P`. Other cached pages stay.
    /// Next open of a `P` makes it again.
    ///
    /// Needed for page too big to keep cached when OS says memory is
    /// short, while small pages stay cached. Page freed after each
    /// leave on a small phone says so itself (`CachedPage::stays_cached`).
    ///
    /// Page on back stack, or still on its way out, is not freed: only
    /// once its `left` ran and it is cached.
    ///
    /// Returns true when a page was freed.
    pub fn free_cached_page<P: 'static>(&mut self) -> bool {
        let page_type: TypeId = TypeId::of::<P>();
        let Some(at) = self.cached.iter().position(|id| self.page_type(*id) == Some(page_type)) else { return false };
        let id: PageId = self.cached.remove(at);
        self.free(id);
        true
    }

    /// What a thread wakes the program's window with (`Waker`), for a thread
    /// that is no page's: one the program starts before its loop runs.
    pub fn waker(&self) -> Waker {
        self.facts.waker.clone()
    }

    /// Adds the font the PC has for arrows and other signs, for characters no
    /// page font has: Segoe UI Symbol on Windows, Apple Symbols on a Mac,
    /// DejaVu Sans on Linux.
    ///
    /// Needed because Roboto has none: "a → b" shows an empty box between the
    /// letters. `start` does it for every program on a PC; one that runs with
    /// no window calls it itself.
    ///
    /// Returns false when the PC has no such file, and on Android, whose own
    /// fonts have the signs.
    pub fn add_symbol_font(&mut self) -> bool {
        door!(self.add_symbol_font_body() -> bool)
    }

    fn add_symbol_font_body(&mut self) -> bool {
        if self.has_symbol_font {
            return true;
        }
        let of_windows: Option<PathBuf> = std::env::var_os("SystemRoot").map(|windows| PathBuf::from(windows).join("Fonts").join("seguisym.ttf"));
        let others = ["/System/Library/Fonts/Apple Symbols.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf"].map(PathBuf::from);
        self.has_symbol_font = of_windows.into_iter().chain(others).any(|file| self.add_fallback_font_file(&file));
        self.has_symbol_font
    }

    /// Adds font file for characters no page font has.
    ///
    /// Needed because such a character draws as empty box: Roboto has no
    /// arrows, so "a → b" shows a box between the letters until a font
    /// with arrows is added here.
    ///
    /// Returns false when file is missing, unreadable, or holds no font.
    pub fn add_fallback_font_file(&mut self, path: &Path) -> bool {
        let is_added: bool = self.assets.text.borrow_mut().add_fallback_font_file(path);
        if is_added {
            for (_, page) in self.stack.iter_mut() {
                page.runtime.dirty = true;
            }
        }
        is_added
    }

    /// Sets device pixels per epx.
    ///
    /// Needed because text is shaped in device pixels: at 150 % a letter
    /// has more pixels, and measured at 100 % it comes out soft and a
    /// little off its place.
    pub fn set_px_per_epx(&mut self, px_per_epx: PxPerEpx) {
        if px_per_epx != self.window.px_per_epx {
            self.window.px_per_epx = px_per_epx;
            self.make_screen_of_size();
        }
    }

    /// Device pixels per epx, as last set.
    pub fn px_per_epx(&self) -> PxPerEpx {
        self.window.px_per_epx
    }

    /// Width and height of last frame in epx. (0, 0) before first frame.
    pub fn size(&self) -> SizeEpx {
        self.window.size
    }

    /// Calls `wake` when a page's file was saved. `wake` runs on another
    /// thread.
    ///
    /// Needed because a window that draws nothing while pages are still
    /// would miss a save: `wake` brings its loop back, next `frame` shows
    /// the save. Kept for a program that follows no file yet
    /// (`follow_page_files_in`).
    pub fn on_page_file_saved(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let given: Arc<dyn Fn() + Send + Sync> = wake.clone();
        self.reload.on_change(move || given());
        self.page_file_wake = Some(wake);
    }

    /// Pages follow their `.gogo` files from now on, in the folder the build
    /// read them from: a save shows in the open window. Called before the
    /// first frame, that frame shows what the files say.
    ///
    /// Needed while a page is being written. Follows only in debug build
    /// with cargo feature `hot-reload`, run where the folder it was built
    /// from still is. Every other build reads no file.
    ///
    /// A save can change a node's look and place. Node added or removed:
    /// build program again.
    pub fn follow_page_files(&mut self) {
        if cfg!(debug_assertions) && Path::new(self.built_folder).is_dir() {
            self.follow_page_files_in(Path::new(self.built_folder));
        }
    }

    /// Pages follow their `.gogo` files in `folder` from now on, which need
    /// not be where build read them, in any build with cargo
    /// feature `hot-reload`: an open page whose file there says something
    /// else than the page shows changes at the next frame, and so does
    /// one at each save. A page asks it with `host.files.follow_page_files_in`.
    ///
    /// Needed by a program that finds its pages' files while it runs, a
    /// release build too: it follows them from then on, and a start that
    /// finds none reads no file.
    ///
    /// Nothing when pages follow `folder` already.
    ///
    /// WARNING: the next frame reads the file of each open page.
    pub fn follow_page_files_in(&mut self, folder: &Path) {
        door!(self.follow_page_files_in_body(folder: &Path))
    }

    /// True while pages follow their `.gogo` files: a save shows in the open
    /// window (`follow_page_files`).
    pub fn is_following_page_files(&self) -> bool {
        self.reload.is_on()
    }

    fn follow_page_files_in_body(&mut self, folder: &Path) {
        if self.page_folder.as_deref() == Some(folder) {
            return;
        }
        let reload: &mut Reloader = &mut self.reload;
        *reload = Reloader::new(self.tables, Sources::dir(folder));
        if let Some(wake) = &self.page_file_wake {
            let wake: Arc<dyn Fn() + Send + Sync> = wake.clone();
            self.reload.on_change(move || wake());
        }
        self.page_folder = Some(folder.to_path_buf());
        for (_, page_ui) in self.stack.iter_mut() {
            page_ui.page.follows.compare_again();
        }
    }

    /// What keeps the pages in step with their files, and the folder of those.
    #[cfg(feature = "live")]
    pub(crate) fn page_files(&self) -> (&Reloader, Option<&Path>) {
        (&self.reload, self.page_folder.as_deref())
    }

    /// Calls `wake`, from another thread, each time a picture a text
    /// named by address lands (Markdown's `![words](address)`).
    ///
    /// Needed by a loop that sleeps while nothing moves: the picture
    /// shows when it lands, not at the next touch. With none, the loop
    /// keeps drawing while one is loading (`is_loading_pictures`).
    #[cfg(feature = "gpu")]
    pub fn on_text_picture_landed(&mut self, wake: impl Fn() + Send + 'static) {
        self.assets.text_pictures.set_wake(Box::new(wake));
    }

    /// One frame, `dt` seconds after last: program's state first
    /// (`App::frame`), then pages: moves page animations, lays out
    /// every changed page for `view`, ends the way of each
    /// page whose root's anim is over.
    ///
    /// Returns true while something still moves, or state or a page
    /// needs more frames (`App::needs_frames`, `Page::needs_frames`).
    /// Host may stop asking for frames on false.
    pub fn frame(&mut self, view: SizeEpx, dt: f32) -> bool {
        door!(self.frame_body(view: SizeEpx, dt: f32) -> bool)
    }

    fn frame_body(&mut self, view: SizeEpx, dt: f32) -> bool {
        // Before state's call: its `frame` reads the screen this frame
        // is laid out for (`DeviceRef::screen`).
        if view != self.window.size {
            self.set_size(view);
        }
        self.app_frame(dt);
        self.frame_after_size(dt) || self.needs_frames()
    }

    /// Takes `view` as frame's size. With no screen of
    /// host's (`set_screen`, `set_screen_and_insets`), makes one of the
    /// size: orientation and class off its shape, no insets.
    ///
    /// Needed apart from a frame: size changes on few frames, and a
    /// frame that changes nothing pays one compare.
    #[cold]
    #[inline(never)]
    fn set_size(&mut self, view: SizeEpx) {
        self.window.size = view;
        if !self.window.is_screen_from_host {
            self.platform.set_screen_and_insets(EdgesEpx::ZERO, Orientation::from_view(view), ScreenClass::from_view(view));
        }
        self.make_screen_of_size();
    }

    /// With no measured screen (`set_screen`): makes screen that pages
    /// and state read (`DeviceRef::screen`) of frame's size, device pixels
    /// per epx and insets as last set.
    fn make_screen_of_size(&mut self) {
        if self.window.is_screen_measured {
            return;
        }
        let safe: EdgesEpx = self.platform.safe;
        self.facts.window.screen = Screen::of_view(self.window.size, self.window.px_per_epx, safe);
        self.facts.window.safe = safe;
    }

    /// State's part of a frame (`App::frame`), after the clock's step.
    ///
    /// Needed apart from pages' part by the loop, which times the two
    /// apart (`FrameNumbers::app`).
    pub(crate) fn app_frame(&mut self, dt: f32) {
        if !self.is_clock_from_host {
            self.facts.now_secs += f64::from(dt);
        }
        self.call_app(|host| A::frame(host, dt));
    }

    /// State's and pages' word at a frame's end on whether they need
    /// more frames (`App::needs_frames`, `Page::needs_frames`): state
    /// first, then each page whose `frame` runs.
    ///
    /// Needed after every `frame` of this frame ran: one of them may
    /// have started work of state's or of another page's.
    #[inline]
    pub(crate) fn needs_frames(&mut self) -> bool {
        self.call_app(|host| A::needs_frames(host)) || self.pages_need_frames()
    }

    /// `Page::needs_frames` of each drawn page, and of each page kept
    /// off screen whose keeping page is drawn: the pages `frame` runs
    /// for. Not of a child page whose box is not drawn.
    ///
    /// Returns true at first page that needs frames.
    fn pages_need_frames(&mut self) -> bool {
        for i in 0..self.stack.order.len() {
            let id: PageId = self.stack.order[i];
            if self.sleeper_count != 0 && self.is_in_hidden_box(id) {
                continue;
            }
            if self.objects[id.index()].as_mut().is_some_and(|object| call_project(false, || object.needs_frames(&self.app))) {
                return true;
            }
        }
        for i in 0..self.kept_off_screen.len() {
            let kept: KeptOffScreen = self.kept_off_screen[i];
            if self.stack.is_ordered(kept.keeper) && self.objects[kept.page.index()].as_mut().is_some_and(|object| call_project(false, || object.needs_frames(&self.app))) {
                return true;
            }
        }
        false
    }

    /// Pages' part of a frame: all of `frame` but state's call. The
    /// loop's, which times state's part and pages' part apart.
    #[cfg(feature = "window")]
    pub(crate) fn frame_after_app(&mut self, view: SizeEpx, dt: f32) -> bool {
        if view != self.window.size {
            self.set_size(view);
        }
        self.frame_after_size(dt)
    }

    /// Pages' part of a frame whose size program has (`set_size`).
    ///
    /// Needed apart from `frame_after_app` so `frame`, which takes the
    /// size before state's call, compares it once.
    #[inline]
    fn frame_after_size(&mut self, dt: f32) -> bool {
        self.frame_program_wide();
        self.frame_pages_of_turn(dt, true)
    }

    /// One frame of the pages of the window whose turn it is, laid out for
    /// `view`: for each window but the one `frame` is called for, after it.
    ///
    /// Needed apart from `frame`: that one also steps what the whole program
    /// has once a frame (state's `frame`, the clock, pages kept off screen),
    /// and a second window must not step it again.
    ///
    /// Returns true while the window needs another frame.
    pub fn frame_window_pages(&mut self, view: SizeEpx, dt: f32) -> bool {
        door!(self.frame_window_pages_body(view: SizeEpx, dt: f32) -> bool)
    }

    fn frame_window_pages_body(&mut self, view: SizeEpx, dt: f32) -> bool {
        if view != self.window.size {
            self.set_size(view);
        }
        self.frame_pages_of_turn(dt, false) || self.pages_need_frames()
    }

    /// What a frame does once for the whole program, before any window's
    /// pages: the language, and each page's saved file.
    #[inline]
    fn frame_program_wide(&mut self) {
        if self.languages.is_stale {
            self.follow_language();
        }
        if let Some(folder) = self.files_asks.page_files.take() {
            self.follow_page_files_in(&folder);
        }
        for (id, page_ui) in self.stack.iter_mut() {
            match page_ui.refresh(&mut self.reload) {
                // Saved file gave page new strings: handler names sit at
                // other ids.
                Ok(true) => {
                    self.files_asks.set_not_shown(id, None);
                    if let Some(object) = self.objects[id.index()].as_mut() {
                        object.read_handler_names(page_ui);
                    }
                }
                Ok(false) => {}
                // Who types is not done, and with live code a build of the save
                // is on its way.
                Err(why) if why.is_typed || (cfg!(feature = "live") && why.needs_build()) => {}
                Err(why) => {
                    eprintln!("the saved page cannot be shown, keeping the last one:\n{why}");
                    self.files_asks.set_not_shown(id, Some(why));
                }
            }
        }
        // Every page has looked at its file: a save from here on is new
        // (`has_saved_page_file`).
        self.reload.take_changed();
        if !self.group_asks.is_empty() || self.assets.images.groups.has_to_tell() {
            self.tell_load_groups();
        }
    }

    /// The frame of the pages of the window whose turn it is.
    /// `is_first_of_frame`: no window had this call yet in this frame of the
    /// program, so what is stepped once a frame is stepped here: pages kept
    /// off screen, pictures of texts that landed.
    #[inline]
    fn frame_pages_of_turn(&mut self, dt: f32, is_first_of_frame: bool) -> bool {
        // Each drawn page's own frame call. What a page asks of `Nav`
        // there is carried out before pages are laid out.
        for i in 0..self.stack.order.len() {
            let id: PageId = self.stack.order[i];
            if self.sleeper_count != 0 && self.is_in_hidden_box(id) {
                continue;
            }
            self.call(id, |page, host| page.frame(host, dt));
        }
        let mut is_moving: bool = false;
        if is_first_of_frame && !self.kept_off_screen.is_empty() {
            is_moving = self.frame_pages_off_screen(dt);
        }
        self.carry_out_requests();
        self.place_code_pictures();
        if is_first_of_frame && self.assets.text_pictures.is_loading() {
            self.take_landed_pictures();
        }
        #[cfg(feature = "ads")]
        self.tell_ad_boxes_whether_loaded();
        let size_px: WholeSizePx = (self.window.size * self.window.px_per_epx).to_whole().at_least_one();
        is_moving |= self.frame_pages(dt, size_px);
        // Repeats of Buttons held down that fell due in this frame: their
        // code runs now, and what it writes is laid out in this frame.
        if self.tell_autorepeats() {
            self.carry_out_requests();
            self.place_code_pictures();
            is_moving |= self.frame_pages(0.0, size_px);
        }
        // Selections of Documents that this frame's layout changed: code
        // that hears one (`on:select=`) runs now, and what it writes is
        // laid out in this frame.
        if self.tell_document_events() {
            self.carry_out_requests();
            self.place_code_pictures();
            is_moving |= self.frame_pages(0.0, size_px);
        }
        // Flips of arrangements that landed in this frame: code that
        // waits for one (`on:arrangement_settled=`) runs now, and what
        // it writes is laid out in this frame. A flip that code makes
        // with no motion lands in the next round.
        for round in 0..SETTLED_ARRANGEMENT_ROUNDS {
            if !self.tell_settled_arrangements() {
                break;
            }
            self.place_code_pictures();
            is_moving |= self.frame_pages(0.0, size_px);
            // Rounds used up: next frame asks again.
            is_moving |= round + 1 == SETTLED_ARRANGEMENT_ROUNDS;
        }
        // Shared items that fly between two pages: the page that
        // leaves starts its own once the page that comes has started.
        if !self.window.shared_flights.is_empty() {
            self.follow_shared_flights();
            is_moving = true;
        }
        // Ways that ended in this frame: `left`, then `arrived` of page
        // on screen. What those calls write is laid out in this frame.
        if self.end_ways() {
            self.carry_out_requests();
            self.place_code_pictures();
            is_moving |= self.frame_pages(0.0, size_px);
        }
        // Only a layout leaves a page to tell, a Surface to write, or
        // another Surface asking for the mouse, so a frame with none
        // asks no page.
        let news: u8 = self.assets.take_layout_news();
        if news != 0 {
            is_moving |= self.do_what_layouts_left(news, size_px);
        }
        // After every layout of this frame: the banner sits on the
        // box as it is drawn now.
        #[cfg(feature = "ads")]
        self.place_ad_banner();
        #[cfg(debug_assertions)]
        self.check_page_kinds();
        is_moving
    }

    /// Takes the pictures of texts that landed since the last frame, and
    /// marks each page that waits for one to be laid out again: its text
    /// is written with the picture in this frame.
    ///
    /// Needed out of line: a frame asks only while a picture is out on
    /// the thread.
    #[cold]
    #[inline(never)]
    fn take_landed_pictures(&mut self) {
        #[cfg(feature = "gpu")]
        {
            let assets: &mut UiAssets = &mut self.assets;
            if assets.text_pictures.take_landed(&mut assets.images) {
                for (_, page_ui) in self.stack.iter_mut() {
                    if page_ui.runtime.is_picture_loading(&page_ui.page) {
                        page_ui.runtime.dirty = true;
                    }
                }
            }
        }
    }

    /// What layouts left this frame to do (`UiAssets::take_layout_news`):
    /// tells each page laid out (`Page::after_layout`), writes the
    /// Surfaces that need their draw commands, finds who has the mouse,
    /// and owes the next GPU frame a look for pictures to free.
    ///
    /// Needed out of line, never folded into `frame`: most frames have
    /// none of it, and folded in it made every frame's own code longer.
    /// A still frame then counted 15 instructions more.
    ///
    /// Returns true while what a page wrote in `after_layout` moves.
    #[cold]
    #[inline(never)]
    fn do_what_layouts_left(&mut self, mut news: u8, size_px: WholeSizePx) -> bool {
        let mut is_moving: bool = false;
        if news & crate::pages::LAYOUT_RAN != 0 {
            let (is_written_moving, is_a_call_owed): (bool, bool) = self.tell_pages_laid_out(size_px);
            // Layouts of what pages wrote there: their Surfaces, their
            // mouse.
            news |= self.assets.take_layout_news();
            if is_a_call_owed {
                // After the take above, which would drop it. The frame
                // that makes the calls is asked for.
                self.assets.note_layout_ran();
            }
            is_moving = is_written_moving | is_a_call_owed;
            is_moving |= self.take_caret_from_under_layers();
        }
        if news & crate::pages::SURFACE_ASKS != 0 {
            self.draw_surfaces();
        }
        if news & crate::pages::MOUSE_CAPTURE_NEWS != 0 {
            self.update_mouse_capture();
        }
        if news & crate::pages::PICTURE_LET_GO != 0 {
            self.has_freed_a_page = true;
        }
        if news & crate::pages::PANE_WINDOW_NEWS != 0 {
            self.follow_pane_windows();
        }
        is_moving
    }

    /// Takes the caret from a field when a layer (`add_layer`) shows a
    /// node that takes touches over the field's middle: a dialog's dark
    /// sheet. The field commits, as when a page opens over its page.
    ///
    /// Needed because a layer never opens over a page, it shows and hides
    /// its own nodes: under its dialog the keyboard stayed up and typed
    /// into a field the user could no longer reach. A toast or a progress
    /// strip that takes no touch there takes nothing.
    ///
    /// Looked at after a frame's layouts only: a layer shows a node by a
    /// layout. A program with no layer, or no field that holds the
    /// caret, pays two compares.
    ///
    /// Returns true when it took the caret: next frame draws field with
    /// none.
    fn take_caret_from_under_layers(&mut self) -> bool {
        if self.window.layers.is_empty() {
            return false;
        }
        let Some((id, field)) = self.caret_holder() else { return false };
        let Some(middle) = self.stack.get(id).layout().map(|layout| layout.rect(field).center()) else { return false };
        let Some(at) = self.stack.order.iter().position(|page| *page == id) else { return false };
        let is_under_a_layer: bool = self.stack.order[at + 1..].iter().any(|above| {
            let page_ui: &PageUi = self.stack.get(*above);
            self.window.layers.contains(above) && page_ui.covers(middle) && page_ui.hit(middle).is_some()
        });
        if !is_under_a_layer {
            return false;
        }
        self.drop_focus_with_children(id, FocusToDrop::Caret);
        self.carry_out_requests();
        true
    }

    /// One frame of each page kept off screen whose keeping page is
    /// drawn: its own `Page::frame`, then its layout, for its own size at
    /// one pixel per epx, with no safe inset and the program's language.
    ///
    /// Needed apart from `frame_pages`, which lays every page out for
    /// the window. Out of line: a program that keeps no page pays one
    /// compare a frame.
    ///
    /// Returns true while one of them moves.
    #[cold]
    #[inline(never)]
    fn frame_pages_off_screen(&mut self, dt: f32) -> bool {
        let mut is_moving: bool = false;
        for i in 0..self.kept_off_screen.len() {
            let kept: KeptOffScreen = self.kept_off_screen[i];
            if self.stack.is_ordered(kept.keeper) {
                self.call(kept.page, |page, host| page.frame(host, dt));
            }
        }
        // What they asked for is done before they are laid out. A page
        // freed on the way is gone from the list.
        self.carry_out_requests();
        for i in 0..self.kept_off_screen.len() {
            let kept: KeptOffScreen = self.kept_off_screen[i];
            if self.stack.is_ordered(kept.keeper) {
                let platform: PagePlatform = PagePlatform::new(EdgesEpx::ZERO, Orientation::from_view(kept.size), ScreenClass::from_view(kept.size), self.platform.locale.clone());
                is_moving |= self.stack.get_mut(kept.page).frame(dt, kept.size_px(), OFF_SCREEN_PX_PER_EPX, &platform, &self.assets);
            }
        }
        is_moving
    }

    /// Lays out again each page kept off screen that was written into
    /// since its frame, when its keeping page is drawn.
    ///
    /// Needed before pages draw (`Page::before_draw`): what a page told
    /// the page it keeps in this frame's `frame` or `after_layout` is in
    /// the texture it draws now.
    #[cfg(feature = "gpu")]
    #[cold]
    #[inline(never)]
    fn relayout_pages_off_screen(&mut self) {
        for i in 0..self.kept_off_screen.len() {
            let kept: KeptOffScreen = self.kept_off_screen[i];
            if self.stack.is_ordered(kept.keeper) && self.stack.get(kept.page).runtime.dirty {
                self.stack.get_mut(kept.page).relayout(kept.size_px(), OFF_SCREEN_PX_PER_EPX, &self.assets);
            }
        }
    }

    /// Keeps `page` off screen for page `keeper`.
    fn keep_off_screen(&mut self, keeper: PageId, handle: OffScreenPage, page: Box<dyn PageObject<A>>, size: SizeEpx) {
        if !self.stack.contains(keeper) {
            return; // asking page was freed before its request's turn
        }
        let id: PageId = self.make(page, true, None, None);
        self.stack.order_remove(id);
        self.parent_of[id.index()] = Some((keeper, NO_NODE));
        self.kept_off_screen.push(KeptOffScreen { handle, page: id, keeper, size });
        self.call(id, |page, host| page.show(host));
    }

    /// Page kept off screen under `page`, as its last frame laid it out.
    /// `None` once the page that kept it is freed, and until the call
    /// that kept it returned.
    ///
    /// Needed by a test, which reads what a page nobody sees holds: its
    /// texts, its rectangles.
    pub fn off_screen_ui(&self, page: OffScreenPage) -> Option<&PageUi> {
        let kept: &KeptOffScreen = self.kept_off_screen.iter().find(|kept| kept.handle == page)?;
        Some(self.stack.get(kept.page))
    }

    /// Calls `Page::after_layout` of page `id`, then lays the page out
    /// again for `size_px` at `px_per_epx` when it wrote something there.
    ///
    /// Returns true when it was laid out again.
    fn tell_page_laid_out(&mut self, id: PageId, size_px: WholeSizePx, px_per_epx: PxPerEpx) -> bool {
        self.stack.get_mut(id).is_layout_new = false;
        self.call(id, |page, host| page.after_layout(host));
        let page_ui: &mut PageUi = self.stack.get_mut(id);
        if !page_ui.runtime.dirty {
            return false;
        }
        page_ui.relayout(size_px, px_per_epx, &self.assets);
        // That layout is of page's own writes: no second call.
        page_ui.is_layout_new = false;
        true
    }

    /// Calls `Page::after_layout` of each drawn page laid out since its
    /// last such call, then lays out again what the page wrote there,
    /// and its child pages. A page kept off screen is called while
    /// its keeping page is drawn.
    ///
    /// Needed after `frame_pages` and not inside it: page's function
    /// gets the program's state, which layout holds while it runs.
    ///
    /// A page laid out by what another page asked for there
    /// (`Host::with_page`, `Nav::go`), and backdrop page whose box
    /// (`backdrop in=`) the page on it moved there, is called in the
    /// same frame, for `AFTER_LAYOUT_ROUNDS` rounds; one still owed its
    /// call then gets it next frame.
    ///
    /// Returns whether what a page wrote there moves, and whether a
    /// page is still owed its call.
    fn tell_pages_laid_out(&mut self, size_px: WholeSizePx) -> (bool, bool) {
        let mut is_moving: bool = false;
        for _ in 0..AFTER_LAYOUT_ROUNDS {
            let mut was_a_page_told: bool = false;
            // The page `backdrop in=` names a box of wrote there, and that
            // box sits elsewhere now, or shows or hides: backdrop page is
            // laid out again in the next round, then told. Not here: it
            // is under that page, so this loop has passed it.
            let mut has_backdrop_box_moved: bool = false;
            for i in 0..self.stack.order.len() {
                let id: PageId = self.stack.order[i];
                if !self.stack.get(id).is_layout_new {
                    continue;
                }
                was_a_page_told = true;
                if self.tell_page_laid_out(id, size_px, self.window.px_per_epx) {
                    is_moving |= self.stack.get(id).runtime.is_moving();
                    is_moving |= self.frame_child_pages_of(id, size_px);
                    has_backdrop_box_moved |= self.window.backdrop_box.is_some_and(|(on_it, _)| on_it == id) && self.has_backdrop_box_moved();
                }
            }
            for i in 0..self.kept_off_screen.len() {
                let kept: KeptOffScreen = self.kept_off_screen[i];
                if !self.stack.get(kept.page).is_layout_new || !self.stack.is_ordered(kept.keeper) {
                    continue;
                }
                was_a_page_told = true;
                if self.tell_page_laid_out(kept.page, kept.size_px(), OFF_SCREEN_PX_PER_EPX) {
                    is_moving |= self.stack.get(kept.page).runtime.is_moving();
                }
            }
            // Only what a call asked of `Nav`, or a backdrop box that
            // moved, lays out a page this round has passed: with neither,
            // no page is owed.
            if !was_a_page_told || !(self.nav.has_asked() || has_backdrop_box_moved) {
                return (is_moving, false);
            }
            self.carry_out_requests();
            self.place_code_pictures();
            is_moving |= self.frame_pages(0.0, size_px);
        }
        (is_moving, true)
    }

    /// True when backdrop page is not where its box (`backdrop_box`) is
    /// now: the box moved or changed size, or showed or hid, since
    /// backdrop page was laid out in it.
    ///
    /// Needed after the page that box is of wrote in its `after_layout`:
    /// only then is a frame laid out once more for the backdrop's sake.
    #[cold]
    #[inline(never)]
    fn has_backdrop_box_moved(&self) -> bool {
        let Some(backdrop) = self.window.backdrop else { return false };
        let in_box: Option<RectEpx> = self.backdrop_box_rect();
        let is_wanted_drawn: bool = self.window.is_backdrop_shown && in_box.is_some();
        is_wanted_drawn != self.stack.is_ordered(backdrop) || in_box.is_some_and(|rect| self.stack.get(backdrop).viewport != Some(rect))
    }

    /// Rectangle backdrop page shows in, on whole device pixels: the box
    /// `backdrop_box` names, as its page has it laid out now.
    ///
    /// Returns `None` while no page names a box, and while the box is not
    /// drawn: gone, hidden, or under such a box, or its page not laid out
    /// yet.
    fn backdrop_box_rect(&self) -> Option<RectEpx> {
        let (on_it, node) = self.window.backdrop_box?;
        if !self.stack.contains(on_it) {
            return None;
        }
        let on_it_ui: &PageUi = self.stack.get(on_it);
        let is_drawn: bool = on_it_ui.kept.is_laid_out() && on_it_ui.runtime.draw_run(&on_it_ui.page, node).is_some();
        is_drawn.then(|| crate::pages::whole_px(on_it_ui.rect_at_last_layout(node), self.window.px_per_epx))
    }

    /// Lays out again each child page of page `parent`, in
    /// that node's rectangle as `parent` has it now, then child pages
    /// of those. As `frame_pages` lays a child page out, with no time
    /// passed.
    ///
    /// Needed after `parent` was laid out a second time in one frame
    /// (`tell_pages_laid_out`): its node may sit elsewhere now.
    ///
    /// Returns true while something of those pages moves.
    fn frame_child_pages_of(&mut self, parent: PageId, size_px: WholeSizePx) -> bool {
        let window: RectEpx = RectEpx::at(PointEpx::ZERO, self.window.size);
        let mut is_moving: bool = false;
        for i in 0..self.child_order.len() {
            let id: PageId = self.child_order[i];
            let Some((in_page, node)) = self.parent_of[id.index()] else { continue };
            if in_page != parent || is_set(&self.is_asleep, id) {
                continue;
            }
            let rect: RectEpx = crate::pages::whole_px(self.stack.get(parent).rect_at_last_layout(node), self.window.px_per_epx);
            is_moving |= self.frame_child_page(id, parent, node, rect, window, 0.0, size_px);
            is_moving |= self.frame_child_pages_of(id, size_px);
        }
        is_moving
    }

    /// Lets go of what the mouse holds in the window whose turn it is: the
    /// page that took its press hears a cancel, and no button counts as
    /// down.
    ///
    /// Needed when the lift of the button will not come: the system took the
    /// pointer, to move a window that opened under it
    /// (`WindowOptions::held_at`).
    pub fn cancel_mouse_press(&mut self) {
        if self.stack.touched_by(MOUSE_ID).is_some() || self.is_pane_dragged() {
            self.pointer(Touch::mouse(Phase::Cancel, self.window.mouse_at, 0.0, self.window.mouse_buttons));
        }
        self.window.mouse_buttons = Buttons::NONE;
    }

    /// Finds who has the mouse now: the Surface of the top page whose
    /// `capture_mouse=` is true, while the window has the keyboard.
    ///
    /// The Surface that loses the mouse with a button down hears
    /// `Cancel`. When a Surface gets it, the cursor goes: what the mouse
    /// pressed is cancelled, and nothing is hovered.
    fn update_mouse_capture(&mut self) {
        let top: PageId = self.top();
        let wanted: Option<NodeId> = if self.facts.window.is_window_focused { self.stack.get(top).runtime.mouse_capture() } else { None };
        if wanted.map(|surface| (top, surface)) == self.window.captured.map(|by| (by.page, by.surface)) {
            return;
        }
        if let Some(old) = self.window.captured {
            if !self.window.mouse_buttons.is_none() && self.stack.contains(old.page) {
                self.hand_to_captured(CapturedMouse::Press(Phase::Cancel), 0.0, Mods::NONE);
            }
            self.window.captured = None;
        }
        let Some(surface) = wanted else { return };
        if self.stack.touched_by(MOUSE_ID).is_some() {
            self.pointer(Touch::mouse(Phase::Cancel, self.window.mouse_at, 0.0, self.window.mouse_buttons));
        }
        self.unhover();
        self.window.captured = Some(CapturedBy { page: top, surface, at: self.window.mouse_at });
        #[cfg(debug_assertions)]
        if self.stack.get(top).runtime.has_two_mouse_captures() {
            eprintln!("two Surfaces of one page say `capture_mouse=true`: the first in the file has the mouse (`{}`)", self.stack.get(top).page.str(self.stack.get(top).page.nodes[surface.index()].name));
        }
    }

    /// Hands the Surface that has the mouse what the mouse did.
    fn hand_to_captured(&mut self, what: CapturedMouse, t: f64, mods: Mods) {
        self.facts.last_input_secs = self.facts.now_secs;
        let Some(by) = self.window.captured else { return };
        let buttons: Buttons = self.window.mouse_buttons;
        let page: &mut PageUi = self.stack.get_mut(by.page);
        let events: EventList = page.input.captured_mouse(&page.page, &mut page.runtime, page.kept.frame(), by.surface, by.at, what, buttons, t, mods);
        self.hand_events(by.page, &events);
    }

    /// True while a Surface has the mouse: its `capture_mouse=` is true,
    /// its page is the top page, and the window has the keyboard
    /// (`set_window_focused`). As the last `frame` found it.
    ///
    /// Needed by a host with its own window, each frame: on true it
    /// hides the cursor, holds it in place and hands every move of the
    /// mouse to `captured_mouse_moved`; on false it frees the cursor and
    /// hands moves to `mouse_moved` again. `start`'s window does both.
    /// Buttons and the wheel go to `mouse_button` and `wheel` as ever.
    pub fn is_mouse_captured(&self) -> bool {
        self.window.captured.is_some()
    }

    /// A captured mouse moved by (`dx`, `dy`), in the mouse's own
    /// counts: what the device reported, before the system speeds a
    /// cursor up. `t`: when, in seconds.
    ///
    /// The Surface that has the mouse hears it: its `on:hover=` with no
    /// button down, its `on:pointer=` with one down. Every move is one
    /// event, none is summed, and none allocates.
    ///
    /// Returns false while no Surface has the mouse.
    pub fn captured_mouse_moved(&mut self, dx: f32, dy: f32, t: f64, mods: Mods) -> bool {
        door!(self.captured_mouse_moved_body(dx: f32, dy: f32, t: f64, mods: Mods) -> bool)
    }

    fn captured_mouse_moved_body(&mut self, dx: f32, dy: f32, t: f64, mods: Mods) -> bool {
        if self.window.captured.is_none() {
            return false;
        }
        self.hand_to_captured(CapturedMouse::Move { dx, dy }, t, mods);
        true
    }

    /// Says which of Shift, Ctrl and Alt are held now (`DeviceRef::mods`). A
    /// host with a window calls it when one goes down or up, and draws a frame
    /// after it.
    ///
    /// Needed apart from the `mods` of a key, a sample and a wheel's turn:
    /// one of these keys alone is no press, and while the mouse is at rest
    /// nothing else says that it is held.
    pub fn set_mods(&mut self, mods: Mods) {
        self.facts.mods = mods;
    }

    /// Says whether program's window is as large as its screen
    /// (`DeviceRef::is_window_maximized`). The `WindowButton`s of its pages
    /// show it (`when maximized`).
    ///
    /// Host says it before `screen_changed`: a page reads it there.
    pub fn set_window_maximized(&mut self, is_maximized: bool) {
        if self.facts.window.is_window_maximized != is_maximized {
            self.facts.window.is_window_maximized = is_maximized;
            self.tell_title_bars_maximized(is_maximized);
        }
    }

    /// Says whether program's window has the keyboard. A window that
    /// loses it frees a captured mouse; one that has it again captures
    /// it again, with no code in a page.
    ///
    /// Needed so a user who goes to another window has their cursor
    /// there. A host that never calls it is taken to have the keyboard.
    pub fn set_window_focused(&mut self, is_focused: bool) {
        door!(self.set_window_focused_body(is_focused: bool))
    }

    fn set_window_focused_body(&mut self, is_focused: bool) {
        if self.facts.window.is_window_focused != is_focused {
            self.facts.window.is_window_focused = is_focused;
            self.assets.note_mouse_capture_news();
        }
        if !is_focused {
            self.close_menu();
            // The release goes to another window.
            self.facts.mods = Mods::NONE;
        } else {
            // The person may come back from the OS's settings.
            self.follow_os_motion();
        }
    }

    /// The drawn page a `Menu` is open on.
    pub(crate) fn page_with_menu(&self) -> Option<PageId> {
        self.stack.order.iter().copied().find(|id| self.stack.get(*id).runtime.is_menu_open())
    }

    /// Closes the open `Menu`, if one is, whichever page it is on.
    ///
    /// Returns whether one was open.
    pub fn close_menu(&mut self) -> bool {
        door!(self.close_menu_body() -> bool)
    }

    fn close_menu_body(&mut self) -> bool {
        let open_on: Option<PageId> = self.page_with_menu();
        if let Some(id) = open_on {
            self.stack.get_mut(id).runtime.close_menu();
        }
        open_on.is_some()
    }

    /// Offers a key to the pages' menus alone: an open `Menu` takes every
    /// key; with none open, a key of an item (`keys=F2`) does what the item
    /// does, for what has the keyboard.
    ///
    /// Needed by a host that has uses of its own for some keys (Ctrl+C
    /// copies), or that hands on no key a control has no use for (F2): it
    /// asks here first. `key` asks here too.
    ///
    /// Returns whether a Menu took it.
    pub fn menu_key(&mut self, key: Key, mods: Mods) -> bool {
        door!(self.menu_key_body(key: Key, mods: Mods) -> bool)
    }

    fn menu_key_body(&mut self, key: Key, mods: Mods) -> bool {
        let Some(id) = self.page_with_menu().or_else(|| self.stack.focused()) else { return false };
        let page: &mut PageUi = self.stack.get_mut(id);
        if !page.kept.is_laid_out() {
            return false;
        }
        let Some(events) = page.input.menu_key(&mut page.page, &mut page.runtime, page.kept.frame(), key, mods) else { return false };
        self.hand_events(id, &events);
        true
    }

    /// Screen's facts, from a host that knows them: what notch and
    /// on-screen keyboard cover at each edge (epx: left, top, right,
    /// bottom), orientation, size class. Pages read them as
    /// `padding_top=safe` and `when screen.landscape`.
    ///
    /// Needed on a phone: its size alone says nothing of a notch, and
    /// its size class counts the screen, not the window. With no call a
    /// program has no insets and reads orientation and class off its
    /// frame's size, which is right for a window on a PC.
    ///
    /// From first call on, `frame` leaves the three alone: host calls
    /// again when one changes. Every page has them from next frame.
    pub fn set_screen_and_insets(&mut self, safe: EdgesEpx, orientation: Orientation, class: ScreenClass) {
        self.window.is_screen_from_host = true;
        self.platform.set_screen_and_insets(safe, orientation, class);
        self.make_screen_of_size();
    }

    /// Sets a measured screen: `screen`, and `safe`, edges pages are
    /// laid out against (cutout's insets, bottom raised over system
    /// bars and a risen keyboard). Pages are drawn at
    /// `screen.px_per_epx`; `padding_top=safe` and `when
    /// screen.landscape` follow `safe` and view's shape.
    ///
    /// Needed by a host that measures its screen (the loop): state and
    /// pages read it (`DeviceRef::screen`), a phone's way
    /// of being held and its density with it, which a frame's size
    /// alone does not say.
    ///
    /// From first call on, `frame` makes no screen of its size: host
    /// calls again when a fact changed, before `frame`, and then tells
    /// state and pages (`screen_changed`).
    pub fn set_screen(&mut self, screen: &Screen, safe: EdgesEpx) {
        self.window.is_screen_measured = true;
        self.window.is_screen_from_host = true;
        self.facts.window.screen = *screen;
        self.facts.window.safe = safe;
        self.window.px_per_epx = screen.px_per_epx;
        let view: SizeEpx = screen.view_epx;
        self.platform.set_screen_and_insets(safe, Orientation::from_view(view), ScreenClass::from_view(view));
        self.platform.epx_per_dp = EpxPerDp(screen.at_least_scale);
    }

    /// Screen every page is laid out against, as state and pages read
    /// it (`DeviceRef::screen`).
    pub fn screen(&self) -> &Screen {
        &self.facts.window.screen
    }

    /// Safe edges every page is laid out against (`DeviceRef::safe`).
    pub fn safe(&self) -> EdgesEpx {
        self.facts.window.safe
    }

    /// Language of every page. `locale`: translated texts (`text=/key`),
    /// `None` for texts as the files have them. `bcp47`: language's tag
    /// (`bg`, `ja`), which text is shaped and broken into lines by.
    ///
    /// Needed by a host that makes its languages' texts itself. A
    /// program that handed its languages over (`set_translations`)
    /// calls `set_language`, which loads the script's font too.
    ///
    /// Every live page has it now, and hears of it
    /// (`Page::language_changed`); a page made later has it from its
    /// `loaded`.
    pub fn set_locale(&mut self, locale: Option<Arc<Locale>>, bcp47: &str) {
        door!(self.set_locale_body(locale: Option<Arc<Locale>>, bcp47: &str))
    }

    fn set_locale_body(&mut self, locale: Option<Arc<Locale>>, bcp47: &str) {
        self.show_locale(locale, bcp47);
        self.carry_out_requests();
    }

    /// Asks each drawn page for the draw commands of its `Surface
    /// draw=commands` nodes that need them (`Page::draw_surface`): one
    /// that shows for the first time, one whose size changed, one whose
    /// page called `PageUi::surface_changed`.
    ///
    /// Needed after the pages are laid out, when each Surface's size is
    /// known, and with no GPU, so a test that runs `Program` alone sees
    /// the commands.
    fn draw_surfaces(&mut self) {
        // A page whose code can't be called would leave its Surfaces empty:
        // they keep what they show.
        #[cfg(feature = "live")]
        if crate::live::is_code_stopped() {
            return;
        }
        for i in 0..self.stack.order.len() + self.kept_off_screen.len() {
            // Drawn pages, then pages kept off screen: theirs show in
            // the textures they are drawn into.
            let id: PageId = if i < self.stack.order.len() { self.stack.order[i] } else { self.kept_off_screen[i - self.stack.order.len()].page };
            let page_ui: &mut PageUi = self.stack.get_mut(id);
            while let Some(ask) = page_ui.runtime.next_surface_to_draw() {
                let mut out: gogo_ui::SurfaceCommands<'_> = page_ui.page.write_surface(ask);
                if let Some(object) = self.objects[id.index()].as_ref() {
                    call_project((), || object.draw_surface(&self.app, ask.surface, &mut out));
                }
            }
        }
    }

    /// Gives each picture a page made in code (`PageUi::set_picture`) its
    /// key. Its Surface names the key from then on.
    ///
    /// Needed with no GPU: a test that runs `Program` alone sees which
    /// picture a Surface shows.
    fn place_code_pictures(&mut self) {
        let Program { stack, assets, .. } = self;
        for (id, page_ui) in stack.iter_mut() {
            for i in 0..page_ui.code_pictures.len() {
                if !page_ui.code_pictures[i].is_size_new {
                    continue;
                }
                page_ui.code_pictures[i].is_size_new = false;
                let (node, width, height): (NodeId, u32, u32) = (page_ui.code_pictures[i].node, page_ui.code_pictures[i].width, page_ui.code_pictures[i].height);
                let key: ImageKey = match page_ui.code_pictures[i].key {
                    Some(key) => key,
                    None => {
                        // Named by page and node: next page in this place
                        // takes the key over, so none is made per open.
                        let key: ImageKey = assets.images.intern(&format!("turbodot://page/{}/node/{}", id.index(), node.index()));
                        page_ui.code_pictures[i].key = Some(key);
                        key
                    }
                };
                // Written at every new picture: the Surface may have
                // shown a texture in between (`set_picture_texture`).
                page_ui.runtime.set_prop(node, prop::SOURCE, key);
                if assets.images.set_size(key, WholeSizePx::new(width, height)) {
                    page_ui.runtime.dirty = true;
                }
            }
        }
    }

    /// Hands one touch of one finger to the page it belongs to. `finger`:
    /// id that stays the same from a finger's down to its up (`MOUSE_ID`
    /// for a mouse). `t`: time in seconds, from any start.
    ///
    /// Finger that comes down goes to topmost drawn page that takes it:
    /// one with a node under the finger that takes input, or one that
    /// takes every touch (`Page::TAKES_EVERY_TOUCH`, the default). Its
    /// moves and its lift go to that same page.
    ///
    /// Page on its way out takes no finger: user touched what shows
    /// under it.
    ///
    /// Returns false when no page took the touch: host hands it to what
    /// is under the pages. Before first frame there is nothing to touch.
    pub fn touch_finger(&mut self, phase: Phase, at: PointEpx, t: f64, finger: u64) -> bool {
        self.pointer(crate::pages::plain_touch(phase, at, t, finger))
    }

    /// `touch_finger` for the mouse's primary button, or for a test with
    /// one finger.
    pub fn touch(&mut self, phase: Phase, at: PointEpx, t: f64) -> bool {
        self.pointer(Touch::mouse(phase, at, t, Buttons::PRIMARY))
    }

    /// Hands one sample of one pointer to the page it belongs to, with
    /// all a device says: tool, buttons, pressure, a pen's lean, keys
    /// held, time platform took the sample. Place in epx.
    ///
    /// Needed for what `touch_finger` cannot say. A host hands every
    /// sample the platform took, in order, also those between two
    /// frames: a brush needs each one. A sample allocates nothing.
    ///
    /// `Down` of a pointer a page already holds goes to that page:
    /// second button of the mouse. A pointer that presses nothing goes
    /// to `hover_sample`.
    ///
    /// Returns false when no page took the sample.
    pub fn pointer(&mut self, touch: Touch) -> bool {
        door!(self.pointer_body(touch: Touch) -> bool)
    }

    fn pointer_body(&mut self, touch: Touch) -> bool {
        self.facts.last_input_secs = self.facts.now_secs;
        self.facts.note_finger(touch.id, touch.phase);
        // The mouse's buttons and place follow every sample of it, also
        // one a host that keeps the buttons itself hands on here: a
        // captured mouse reads them (`mouse_button` after a press that
        // began uncaptured, the `Cancel` when a Surface takes the mouse).
        if touch.phase == Phase::Down {
            self.window.pressed_at = Some(touch.at);
        }
        if touch.id == MOUSE_ID {
            self.window.mouse_buttons = if touch.phase == Phase::Up { Buttons::NONE } else { touch.buttons };
            self.facts.is_mouse_held = !self.window.mouse_buttons.is_none();
            self.note_mouse(touch.at);
        }
        if !self.stack.get(self.top()).kept.is_laid_out() {
            return false;
        }
        if self.follow_pane_drag(&touch) {
            return true;
        }
        let held_by: Option<PageId> = self.stack.touched_by(touch.id);
        // A press no page takes still goes to page whose field holds the
        // text caret, so the field ends its edit.
        let taker: Option<PageId> = if touch.phase == Phase::Down && held_by.is_none() { self.taker_of_press(&touch).or_else(|| self.caret_holder().map(|(id, _)| id)) } else { held_by };
        if touch.phase == Phase::Down && held_by.is_none() {
            self.note_dock_use(touch.at, taker);
        }
        let Some(id) = taker else { return false };
        if touch.phase == Phase::Down && touch.id == MOUSE_ID {
            // Read at each press: the person may have changed it meanwhile.
            let time: Duration = self.device().double_click_time();
            self.stack.get_mut(id).input.set_double_click_time(time);
        }
        let had: Option<NodeId> = self.stack.get(id).input.focused();
        let events: EventList = self.stack.pointer_to(id, touch, self.window.px_per_epx, &self.assets);
        let has: Option<NodeId> = self.stack.get(id).input.focused();
        if has.is_some() && has != had {
            self.take_focus_from_the_rest(id);
        }
        let dragged_out: Option<NodeId> = events.iter().find(|event| matches!(event.kind, gogo_ui::EventKind::DragOut(_))).map(|event| event.node);
        self.nav.is_dragged_out = dragged_out.is_some();
        self.hand_events(id, &events);
        if let Some(row) = dragged_out {
            self.nav.is_dragged_out = false;
            self.start_pane_drag(&touch, (id, row));
        }
        true
    }

    /// A press gave a node of page `id` the keyboard: every other page that
    /// is in it, or that it is in, lets go, and hears the edit a field of it
    /// had not committed.
    ///
    /// Needed because each page keeps a focus of its own, and keys go to the
    /// topmost page that has one: after a press beside a pane, the page in
    /// the pane went on taking the keys.
    ///
    /// Gotcha: the page under a dialog keeps its focus: keys go on from the
    /// button that opened the dialog once that is gone.
    #[cold]
    #[inline(never)]
    pub(crate) fn take_focus_from_the_rest(&mut self, id: PageId) {
        let outermost = |program: &Program<A>, page: PageId| std::iter::successors(Some(page), |page| program.parent_of[page.index()].map(|(parent, _)| parent)).last();
        let of_press: Option<PageId> = outermost(self, id);
        for place in 0..self.stack.order.len() {
            let Some(&other) = self.stack.order.get(place) else { return };
            if other == id || self.stack.get(other).input.focused().is_none() || outermost(self, other) != of_press {
                continue;
            }
            let page_ui: &mut PageUi = self.stack.get_mut(other);
            let events: EventList = page_ui.input.focus_on(&page_ui.page, &mut page_ui.runtime, page_ui.kept.frame(), None);
            self.hand_events(other, &events);
        }
    }

    /// `pointer` for a host that has the sample's place from the
    /// platform in device pixels: `window_px`, from the window's top
    /// left corner. `touch.at` is not read.
    ///
    /// Needed so the divide by the screen's scale is made once, here,
    /// and a box that works in pixels (a painting) gets the platform's
    /// numbers untouched: `PointerSample::window_px` is `window_px`,
    /// bit for bit. A box gets its place in epx as from `pointer`.
    ///
    /// Returns false when no page took the sample. A sample allocates
    /// nothing.
    pub fn pointer_px(&mut self, window_px: PointPx, touch: Touch) -> bool {
        self.pointer(Touch { at: window_px / self.window.px_per_epx, window_px: Some(window_px), ..touch })
    }

    /// Mouse moved to `at`, with `mods` held, at time `t`.
    ///
    /// Needed so a host with a window has one call per mouse event: a
    /// move with a button down is a move of the mouse's press; with none
    /// down it is a hover.
    ///
    /// Returns false when no page took it.
    pub fn mouse_moved(&mut self, at: PointEpx, t: f64, mods: Mods) -> bool {
        door!(self.mouse_moved_body(at: PointEpx, t: f64, mods: Mods) -> bool)
    }

    fn mouse_moved_body(&mut self, at: PointEpx, t: f64, mods: Mods) -> bool {
        // A captured mouse has no place: its moves come through
        // `captured_mouse_moved`.
        if self.window.captured.is_some() {
            return true;
        }
        self.note_mouse(at);
        if let Some(MiddleDrag { page, node, at: before }) = self.window.middle_drag.take_if(|drag| self.stack.is_ordered(drag.page)) {
            self.stack.get_mut(page).drag_scroll(node, at - before);
            self.window.middle_drag = Some(MiddleDrag { page, node, at });
            return true;
        }
        let sample: Touch = Touch { mods, ..Touch::mouse(Phase::Move, at, t, self.window.mouse_buttons) };
        if self.window.mouse_buttons.is_none() { self.hover_sample(sample) } else { self.pointer(sample) }
    }

    /// One mouse button went down or lifted at `at`. `button`: one
    /// of `Buttons::PRIMARY` (left), `SECONDARY` (right), `MIDDLE`.
    ///
    /// Needed because the mouse is one pointer: its press starts with
    /// its first button and ends when its last one lifts. A button in
    /// between is a move with another set of buttons, and this call
    /// keeps that set.
    ///
    /// The middle button drags a `Scroll allow=both` with more than it shows,
    /// as a hand moves a map, where no box takes that button.
    ///
    /// Returns false when no page took it.
    pub fn mouse_button(&mut self, button: Buttons, is_down: bool, at: PointEpx, t: f64, mods: Mods) -> bool {
        door!(self.mouse_button_body(button: Buttons, is_down: bool, at: PointEpx, t: f64, mods: Mods) -> bool)
    }

    fn mouse_button_body(&mut self, button: Buttons, is_down: bool, at: PointEpx, t: f64, mods: Mods) -> bool {
        let before: Buttons = self.window.mouse_buttons;
        self.window.mouse_buttons = if is_down { before.with(button) } else { before.without(button) };
        self.facts.is_mouse_held = !self.window.mouse_buttons.is_none();
        if button == Buttons::MIDDLE && self.window.captured.is_none() {
            let had: Option<MiddleDrag> = self.window.middle_drag.take();
            if is_down && before.is_none() {
                self.window.middle_drag = self.dragged_by_middle(at);
            }
            if had.is_some() || self.window.middle_drag.is_some() {
                self.note_mouse(at);
                return true;
            }
        }
        let Some(phase) = Phase::of_mouse_buttons(before, self.window.mouse_buttons) else { return false };
        if self.window.captured.is_some() {
            self.hand_to_captured(CapturedMouse::Press(phase), t, mods);
            return true;
        }
        self.note_mouse(at);
        self.pointer(Touch { mods, ..Touch::mouse(phase, at, t, self.window.mouse_buttons) })
    }

    /// What the middle button drags from `at` on: a scroller of the topmost
    /// page there, else of the page whose box that one is in.
    fn dragged_by_middle(&self, at: PointEpx) -> Option<MiddleDrag> {
        let mut around: Option<PageId> = None;
        for id in self.stack.order.iter().rev().copied().filter(|id| self.gets_wheel(*id, at)) {
            if around.is_some_and(|around| around != id) {
                continue;
            }
            match self.stack.get(id).middle_button_at(at) {
                MiddleButton::Drags(node) => return Some(MiddleDrag { page: id, node, at }),
                MiddleButton::IsTaken => return None,
                MiddleButton::PassesOn => {}
            }
            if around.is_some() || self.stack.get(id).is_modal {
                around = Some(self.page_around(id)?);
            }
        }
        None
    }

    /// Whether a turn of the wheel at `at` may be for page `id`: it is there,
    /// and no page is drawn over it there.
    fn gets_wheel(&self, id: PageId, at: PointEpx) -> bool {
        !self.is_leaving(id) && self.stack.get(id).covers(at) && !(self.parent_of[id.index()].is_some() && self.is_child_covered_at(id, at, PageUi::hit_by_wheel))
    }

    /// True for page on its way out, and for a child page of one.
    pub(crate) fn is_leaving(&self, id: PageId) -> bool {
        let mut page: PageId = id;
        loop {
            if self.window.on_their_way.iter().any(|moving| moving.page == page && moving.way == Way::Leaves) {
                return true;
            }
            match self.parent_of[page.index()] {
                Some((parent, _)) => page = parent,
                None => return false,
            }
        }
    }

    /// One frame of every live page. Child page comes after
    /// it: it is laid out in its node's rectangle as that page has it
    /// this frame, with what is left of the safe insets there, and is
    /// drawn where an anim has that node now, as see-through as it.
    ///
    /// A page its box keeps asleep is not laid out, nor are its child
    /// pages. A child page whose box is not drawn is laid out (it shows
    /// at once when its box does) and told that it hides or shows
    /// (`tell_box_shown`).
    ///
    /// Returns true while something still moves.
    fn frame_pages(&mut self, dt: f32, size_px: WholeSizePx) -> bool {
        let mut is_moving: bool = false;
        if self.window.backdrop_box.is_some() {
            is_moving = self.frame_pages_around_backdrop_box(dt, size_px);
        } else {
            let Program { stack, assets, platform, parent_of, window, facts, .. } = self;
            let px_per_epx: &PxPerEpx = &window.px_per_epx;
            // Asked once, not of each page: a program with one window pays
            // one compare a frame for the windows it does not have.
            let has_one_window: bool = facts.has_one_window();
            for (id, page) in stack.iter_mut() {
                if parent_of[id.index()].is_none() && (has_one_window || facts.is_in_turn(id)) {
                    is_moving |= page.frame(dt, size_px, *px_per_epx, platform, assets);
                    page.pose = page.root_pose();
                }
            }
        }
        let has_one_window: bool = self.facts.has_one_window();
        let window: RectEpx = RectEpx { x: Epx(0.0), y: Epx(0.0), w: self.window.size.w, h: self.window.size.h };
        // By place, not by a copy of the list: a page told that its box
        // shows or hides (`tell_box_shown`) may ask for a child page,
        // which is set after this loop.
        for i in 0..self.child_order.len() {
            let id: PageId = self.child_order[i];
            let Some((parent, node)) = self.parent_of[id.index()] else { continue };
            if (self.sleeper_count != 0 && self.is_asleep_or_under_one(id)) || !(has_one_window || self.facts.is_in_turn(id)) {
                continue;
            }
            let parent_ui: &PageUi = self.stack.get(parent);
            let is_parent_laid_out: bool = parent_ui.kept.is_laid_out();
            let rect: RectEpx = if is_parent_laid_out { crate::pages::whole_px(parent_ui.rect_at_last_layout(node), self.window.px_per_epx) } else { RectEpx::new(0.0, 0.0, 0.0, 0.0) };
            // Whether the box is drawn, by the test drawing uses
            // (`list_page_with_children`). Known only for a box of a page
            // that is drawn itself; else it is as it was.
            let was_box_hidden: bool = is_set(&self.is_box_hidden, id);
            // One kept behind the page its box shows is not drawn there.
            let is_box_hidden: bool = if self.is_behind(id) {
                true
            } else if node != NO_NODE && is_parent_laid_out && self.stack.is_ordered(parent) {
                parent_ui.runtime.draw_run(&parent_ui.page, node).is_none()
            } else {
                was_box_hidden
            };
            if is_box_hidden != was_box_hidden {
                self.tell_box_shown(id, !is_box_hidden);
            }
            // A page of a parent nobody sees, which a pane's window may
            // show, or showed until that window closed.
            if (self.has_pane_views() || !self.windows.shown_by_pane_window.is_empty()) && is_set(&self.is_box_hidden, parent) {
                self.follow_page_in_pane_window(id, parent, node);
            }
            let moves: bool = self.frame_child_page(id, parent, node, rect, window, dt, size_px);
            // What moves where nobody sees it asks for no frame: nor a page in
            // a page whose box is not drawn, as a chat of a project behind
            // another tab.
            is_moving |= moves && !is_box_hidden && !self.is_in_hidden_box(id);
        }
        if !self.windows.pages_behind.is_empty() {
            self.put_asleep_behind();
        }
        is_moving
    }

    /// Lays the child page `id` out in its box `node` of `parent`, at
    /// `rect`, and says where it is drawn: in the box, moved and faded
    /// with it; or, when the box gives it a size of its own
    /// (`PageUi::set_child_page_size`), at that size as on a device of it,
    /// drawn smaller to fit the box (`PageFit`). A size class the box says
    /// (`PageUi::set_child_page_class`) takes the place of its size's.
    ///
    /// Returns true while something of the page moves.
    #[allow(clippy::too_many_arguments)]
    fn frame_child_page(&mut self, id: PageId, parent: PageId, node: NodeId, rect: RectEpx, window: RectEpx, dt: f32, size_px: WholeSizePx) -> bool {
        let parent_ui: &PageUi = self.stack.get(parent);
        let node_pose: Option<PagePose> = parent_ui.drawn_pose(node);
        let (size, class): (Option<SizeEpx>, Option<ScreenClass>) = if node == NO_NODE { (None, None) } else { (parent_ui.child_page_size(node), parent_ui.child_page_class(node)) };
        // A page in a zoomed box is larger with it: laid out at the zoom, or,
        // at a size of its own, drawn at it.
        let zoom: f32 = if node == NO_NODE { 1.0 } else { parent_ui.runtime.resolved().zoom_of(node) };
        let clip: Option<RectEpx> = size.and_then(|_| parent_ui.clip_of(node));
        let page: &mut PageUi = self.stack.get_mut(id);
        page.runtime.set_outer_zoom(if size.is_none() { zoom } else { 1.0 });
        let moves: bool = match size {
            None => {
                page.viewport = Some(rect);
                page.fit = None;
                page.screen = None;
                let moves: bool = page.frame(dt, size_px, self.window.px_per_epx, &self.platform.residual(window, rect).in_class(class), &self.assets);
                page.pose = PagePose::both(node_pose, page.root_pose());
                moves
            }
            Some(size) => {
                let fit: PageFit = PageFit::of(size, rect, zoom);
                page.viewport = Some(RectEpx { x: rect.x, y: rect.y, w: size.w, h: size.h });
                page.fit = Some(fit);
                // The screen moves with the box, not with the page's own
                // slide: a device's screen stays where it is.
                // What the box's own page leaves of the box, scrolled partly
                // out of view, is all that shows of the screen and takes a
                // press.
                let corner: PointEpx = fit.to_window(PointEpx { x: rect.x, y: rect.y });
                let (dx, dy): (Epx, Epx) = node_pose.map_or((Epx::ZERO, Epx::ZERO), |pose| (pose.offset_x, pose.offset_y));
                let screen: RectEpx = RectEpx { x: corner.x + dx, y: corner.y + dy, w: size.w * fit.scale, h: size.h * fit.scale };
                page.screen = Some(clip.map_or(screen, |clip| clip.intersect(&screen)));
                let moves: bool = page.frame(dt, size_px, self.window.px_per_epx, &self.platform.on_device(size).in_class(class), &self.assets);
                // The root's own slide is in the page's size: smaller with it.
                let root_pose: Option<PagePose> = page.root_pose().map(|pose| PagePose { offset_x: pose.offset_x * fit.scale, offset_y: pose.offset_y * fit.scale, ..pose });
                page.pose = PagePose::both(node_pose, root_pose);
                moves
            }
        };
        // A parent page that asked (`PageUi::hear_layouts_of`) hears of each
        // layout of its child page, and so does that of a child page that
        // explains a box (`PageUi::explain_size_of`), which has a new story
        // at each: in this frame (`Page::after_layout`), and what it writes
        // there is drawn in this frame too.
        let page: &PageUi = self.stack.get(id);
        if page.is_layout_new && (page.explained().is_some() || self.stack.get(parent).hears_layouts_of(node)) {
            self.stack.get_mut(parent).is_layout_new = true;
        }
        moves
    }

    /// True for a page its box keeps asleep, and for a child page of
    /// one, however deep.
    fn is_asleep_or_under_one(&self, id: PageId) -> bool {
        let mut page: PageId = id;
        loop {
            if is_set(&self.is_asleep, page) {
                return true;
            }
            match self.parent_of[page.index()] {
                Some((parent, _)) => page = parent,
                None => return false,
            }
        }
    }

    /// True for a child page whose box is not drawn, and for a child
    /// page of one, however deep: nobody sees it.
    ///
    /// A page in a pane window is seen in that window, also while the box
    /// of the page with the Dock is not drawn: a file in a window of its
    /// own, whose project is behind another tab.
    pub(crate) fn is_in_hidden_box(&self, id: PageId) -> bool {
        let mut page: PageId = id;
        // The box in `page` of the page below it on the way up.
        let mut below: Option<NodeId> = None;
        loop {
            if is_set(&self.is_box_hidden, page) && !below.is_some_and(|node| self.is_box_in_pane_window(page, node)) {
                return true;
            }
            match self.parent_of[page.index()] {
                Some((parent, node)) => (page, below) = (parent, Some(node)),
                None => return false,
            }
        }
    }

    /// The box of child page `id` is drawn again (`is_shown`), or is
    /// not drawn any more: the page hears `show`, or lets go of the
    /// keyboard and hears `covered`, each with its child pages, as a page
    /// that a fullscreen page uncovers or covers.
    ///
    /// Needed so a page nobody sees gets no `frame` call and keeps no
    /// frames coming (a starfield in a hidden box kept the program
    /// drawing), and knows when it is back.
    ///
    /// It lets go of every focus, a button's too, not only a field's
    /// caret: no key may reach a page nobody sees. A hidden tab's page
    /// that kept a button's focus took Ctrl+F from the tab picked after
    /// it.
    ///
    /// A child page that a pane window shows stays seen, and hears nothing
    /// (`follow_page_in_pane_window`).
    fn tell_box_shown(&mut self, id: PageId, is_shown: bool) {
        *slot_of(&mut self.is_box_hidden, id) = !is_shown;
        // One another page was opened over is told by that page's leaving.
        let hears: bool = !is_set(&self.is_passed, id);
        if is_shown {
            self.sleeper_count -= 1;
            if hears {
                self.call_with_children_in_box(id, |page, host| page.show(host));
            }
            // All of the page is seen again.
            if self.has_pane_views() {
                let Program { windows, parent_of, .. } = self;
                windows.shown_by_pane_window.retain(|child| parent_of[child.index()].is_none_or(|(parent, _)| parent != id));
            }
        } else {
            self.sleeper_count += 1;
            if self.has_pane_views() {
                self.note_pages_in_pane_windows(id);
            }
            self.drop_focus_in_box(id);
            if hears {
                self.call_with_children_in_box(id, |page, host| page.covered(host));
            }
        }
    }

    /// Calls `f` with page `id`, then with each child page of it and theirs
    /// (`call_with_children`), but for a child page that a pane window
    /// shows while the box of `id` is not drawn.
    fn call_with_children_in_box(&mut self, id: PageId, f: fn(&mut dyn PageObject<A>, &mut Host<'_, A>)) {
        self.call(id, f);
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) && !is_set(&self.is_asleep, child) && !self.windows.shown_by_pane_window.contains(&child) {
                self.call_with_children(child, f);
            }
        }
    }

    /// Takes every focus from page `id` and from its child pages
    /// (`drop_focus_with_children`), but for a child page that a pane
    /// window shows while the box of `id` is not drawn.
    fn drop_focus_in_box(&mut self, id: PageId) {
        if self.windows.shown_by_pane_window.is_empty() {
            return self.drop_focus_with_children(id, FocusToDrop::Any);
        }
        self.drop_focus_of(id, FocusToDrop::Any);
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) && !self.windows.shown_by_pane_window.contains(&child) {
                self.drop_focus_with_children(child, FocusToDrop::Any);
            }
        }
    }

    /// One frame of every live page that is no child page, while a page
    /// says which of its boxes backdrop page shows in (`backdrop_box`):
    /// every other page first, then backdrop page in that box.
    ///
    /// Needed apart from `frame_pages`' own loop: backdrop page's
    /// rectangle comes from the layout of the page on it, in this same
    /// frame, so it is laid out after that page and not in slot order.
    /// Out of line: a program with no such page pays one compare a
    /// frame.
    ///
    /// Returns true while something of those pages moves.
    #[cold]
    #[inline(never)]
    fn frame_pages_around_backdrop_box(&mut self, dt: f32, size_px: WholeSizePx) -> bool {
        let backdrop: Option<PageId> = self.window.backdrop;
        let Program { stack, assets, platform, parent_of, window, facts, .. } = self;
        let px_per_epx: &PxPerEpx = &window.px_per_epx;
        let mut is_moving: bool = false;
        for (id, page) in stack.iter_mut() {
            if parent_of[id.index()].is_none() && Some(id) != backdrop && facts.is_in_turn(id) {
                is_moving |= page.frame(dt, size_px, *px_per_epx, platform, assets);
                page.pose = page.root_pose();
            }
        }
        is_moving | self.frame_backdrop_in_its_box(dt, size_px)
    }

    /// One frame of backdrop page in the box `backdrop_box` names: laid
    /// out in that box's rectangle as its page has it now, on whole
    /// device pixels, with what is left of the safe insets there. The
    /// rectangle is where layout puts the box: backdrop page does not
    /// move or fade with the page on it.
    ///
    /// While the box is not drawn (gone, hidden, or under such a box)
    /// backdrop page is out of draw order: not drawn, no touch, as a
    /// child page in such a box.
    ///
    /// Returns true while something of backdrop page moves.
    fn frame_backdrop_in_its_box(&mut self, dt: f32, size_px: WholeSizePx) -> bool {
        let Some(backdrop) = self.window.backdrop else { return false };
        let box_rect: Option<RectEpx> = self.backdrop_box_rect();
        let is_wanted_drawn: bool = self.window.is_backdrop_shown && box_rect.is_some();
        if is_wanted_drawn != self.stack.is_ordered(backdrop) {
            if is_wanted_drawn {
                self.order_bottom_with_children(backdrop);
            } else {
                self.order_remove_with_children(backdrop);
            }
            // A page that comes into draw order is owed its
            // `after_layout`, and who has the mouse may differ.
            self.assets.note_layout_ran();
        }
        let Some(rect) = box_rect else { return false };
        let window: RectEpx = RectEpx::at(PointEpx::ZERO, self.window.size);
        let page: &mut PageUi = self.stack.get_mut(backdrop);
        page.viewport = Some(rect);
        let is_moving: bool = page.frame(dt, size_px, self.window.px_per_epx, &self.platform.residual(window, rect), &self.assets);
        page.pose = page.root_pose();
        is_moving
    }

    /// Puts `id` at the bottom of draw order, then its child pages, in
    /// the order set.
    fn order_bottom_with_children(&mut self, id: PageId) {
        let mut at: usize = 0;
        self.order_at_with_children(id, &mut at);
    }

    /// Puts `id` at place `at` of draw order and its child pages after
    /// it; `at` ends one past the last of them.
    fn order_at_with_children(&mut self, id: PageId, at: &mut usize) {
        self.stack.order.retain(|other| *other != id);
        let order: &mut Vec<PageId> = &mut self.stack.order;
        order.insert((*at).min(order.len()), id);
        *at += 1;
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) && !is_set(&self.is_asleep, child) {
                self.order_at_with_children(child, at);
            }
        }
    }

    /// Makes `page` the backdrop page, in place of one set before.
    fn set_backdrop_object(&mut self, page: Box<dyn PageObject<A>>) {
        if let Some(before) = self.window.backdrop.take() {
            self.order_remove_with_children(before);
            self.free(before);
        }
        let id: PageId = self.make(page, true, None, None);
        self.window.backdrop = Some(id);
        self.order_drawn_pages();
        self.call(id, |page, host| page.show(host));
    }

    /// Makes `page` a layer above every page.
    fn add_layer_object(&mut self, page: Box<dyn PageObject<A>>) {
        let id: PageId = self.make(page, true, None, None);
        // A layer never keeps a touch beside its nodes: one that did
        // would leave every page under it dead.
        self.stack.get_mut(id).is_modal = false;
        self.window.layers.push(id);
        self.order_drawn_pages();
        self.call(id, |page, host| page.show(host));
    }

    /// Makes `page` a child page of page `parent` in its box `node`, in
    /// place of a child page set there before.
    fn set_child_page(&mut self, parent: PageId, node: NodeId, page: Box<dyn PageObject<A>>) {
        if !self.stack.contains(parent) {
            return; // asking page was freed before its request's turn
        }
        // The page shown in the box, when the new one takes its state
        // (`FileOnlyPage::keeping_state`): out of the box first, so the
        // new page is made from it, then freed.
        let replaced: Option<PageId> = if page.keeps_state() { self.child_order.iter().copied().find(|id| self.parent_of[id.index()] == Some((parent, node)) && !is_set(&self.is_asleep, *id)) } else { None };
        if let Some(old) = replaced {
            self.parent_of[old.index()] = None;
        }
        self.remove_child_page(parent, node);
        let plays_entrances: bool = page.plays_entrances();
        let id: PageId = self.make(page, true, Some((parent, node)), replaced);
        if let Some(old) = replaced {
            self.end_child_page(old);
        }
        self.child_order.push(id);
        // A page with its entrances off (`FileOnlyPage::without_entrances`) is
        // in place at once: its `page_transition` would turn it in at each
        // letter typed in its file.
        if plays_entrances {
            self.start_way(id, Way::ComesIn, PageSlot::ForwardEnter);
        }
        if self.stack.is_ordered(parent) {
            self.order_drawn_pages();
        } else {
            self.stack.order_remove(id);
        }
        self.call(id, |page, host| page.show(host));
    }

    /// Takes every child page out of box `node` of page `parent`, the
    /// one shown and the ones asleep (`show_child_page`), and frees
    /// them, with their own child pages. Each hears `left` first, after
    /// its field's commit, as a leaving page does (`start_leave`). What
    /// the program saved of the box's pages is dropped.
    ///
    /// Needed with the `left` call: it is a page's last call with
    /// `host`, where it gives back what it took in program's state.
    fn remove_child_page(&mut self, parent: PageId, node: NodeId) {
        if !self.stack.contains(parent) {
            return; // asking page was freed before its request's turn
        }
        self.end_ways_in(parent, node);
        // The last first: a page opened over another goes before it.
        while let Some(child) = self.child_order.iter().rev().copied().find(|id| self.parent_of[id.index()] == Some((parent, node))) {
            self.end_child_page(child);
        }
        self.saved_asleep.retain(|saved| (saved.parent, saved.node) != (parent, node));
    }

    /// Frees child page `child` with its own child pages, after its
    /// field's commit and each one's `left`.
    fn end_child_page(&mut self, child: PageId) {
        self.drop_focus_with_children(child, FocusToDrop::Any);
        self.call_with_every_child(child, |page, host| page.left(host));
        self.free(child);
    }

    /// The page box `node` of page `parent` keeps under `key`, shown or
    /// asleep.
    fn kept_child(&self, parent: PageId, node: NodeId, key: &ItemKey) -> Option<PageId> {
        self.child_order.iter().copied().find(|id| self.parent_of[id.index()] == Some((parent, node)) && self.kept_key.get(id.index()).and_then(Option::as_ref) == Some(key))
    }

    /// Shows in box `node` of page `parent` the page it keeps under
    /// `key` (`Nav::show_child_page`): one asleep wakes and hears
    /// `show`; one the program freed when memory was short is made
    /// again from what it saved (`Restorable::restore`); else `make`
    /// makes it. The page the box showed goes asleep (`put_asleep`); one
    /// that `set_child_page` put there is freed. Pages opened over either
    /// (`open_inside`) go and come with it.
    fn show_child_page(&mut self, parent: PageId, node: NodeId, key: ItemKey, make: MakePage<A>) {
        if !self.stack.contains(parent) {
            return; // asking page was freed before its request's turn
        }
        self.end_ways_in(parent, node);
        if let Some(shown) = self.child_at(parent, node) {
            let first: PageId = self.first_page_under(shown);
            match self.kept_key.get(first.index()).and_then(Option::as_ref) {
                Some(shown_key) if *shown_key == key => return,
                Some(_) => self.put_asleep(shown),
                None => self.end_with_pages_over(first),
            }
        }
        if let Some(kept) = self.kept_child(parent, node, &key) {
            // Kept behind for its pane windows: it never slept.
            if self.is_behind(kept) {
                self.come_from_behind(kept);
                if self.stack.is_ordered(parent) {
                    self.order_drawn_pages();
                }
                return;
            }
            // With pages opened over it, as it was left: the last of them.
            let kept: PageId = self.last_page_over(kept);
            self.wake_from(kept);
            if self.stack.is_ordered(parent) {
                self.order_drawn_pages();
            }
            self.call_with_children(kept, |page, host| page.show(host));
            return;
        }
        let saved: Option<SavedAsleep> = self.saved_asleep.iter().position(|saved| (saved.parent, saved.node) == (parent, node) && saved.key == key).map(|at| self.saved_asleep.swap_remove(at));
        let restored: Option<Box<dyn PageObject<A>>> = saved.and_then(|saved| {
            let restore = self.restorers.iter().find(|restorer| restorer.page_type == saved.page_type)?.restore;
            call_project(None, || restore(saved.saved, &mut self.app))
        });
        let Some(page) = restored.or_else(|| call_project(None, || Some(make()))) else { return };
        let id: PageId = self.make(page, true, Some((parent, node)), None);
        *slot_of(&mut self.kept_key, id) = Some(key);
        self.child_order.push(id);
        self.start_way(id, Way::ComesIn, PageSlot::ForwardEnter);
        if self.stack.is_ordered(parent) {
            self.order_drawn_pages();
        } else {
            self.stack.order_remove(id);
        }
        self.call(id, |page, host| page.show(host));
    }

    /// Puts child page `id` asleep: its field lets go of the caret (the
    /// field commits, and the page hears the `change`), it hears
    /// `covered` with its child pages, and all of them leave draw order.
    ///
    /// Needed in that order, a covered page's: the page's last calls
    /// come while it is still a drawn page.
    fn put_asleep(&mut self, id: PageId) {
        // Windows show pane windows of it: it stays laid out for them.
        if self.has_pane_windows_of(id) {
            return self.put_behind(id);
        }
        // Its box was not drawn: it heard `covered` then, and hears one
        // `show` when it wakes.
        if !is_set(&self.is_box_hidden, id) {
            self.drop_focus_with_children(id, FocusToDrop::Caret);
            self.call_with_children(id, |page, host| page.covered(host));
        }
        self.fall_asleep(id);
        // The pages that show under an overlay: they heard `covered` as it
        // opened over them.
        let mut under: Option<PageId> = self.page_under(id);
        while let Some(page) = under.filter(|page| !is_set(&self.is_asleep, *page)) {
            self.fall_asleep(page);
            under = self.page_under(page);
        }
    }

    /// Takes child page `id`, with its child pages, out of draw order: it
    /// is asleep from here on. It hears nothing of it.
    fn fall_asleep(&mut self, id: PageId) {
        if std::mem::take(slot_of(&mut self.is_box_hidden, id)) {
            self.sleeper_count -= 1;
        }
        self.order_remove_with_children(id);
        *slot_of(&mut self.is_asleep, id) = true;
        self.sleeper_count += 1;
    }

    /// Frees the page box `node` of page `parent` keeps under `key`,
    /// shown or asleep (`Nav::close_child_page`), and what the program
    /// saved of it.
    fn close_child_page(&mut self, parent: PageId, node: NodeId, key: ItemKey) {
        if !self.stack.contains(parent) {
            return; // asking page was freed before its request's turn
        }
        if let Some(kept) = self.kept_child(parent, node, &key) {
            self.end_ways_in(parent, node);
            self.end_with_pages_over(kept);
        }
        self.saved_asleep.retain(|saved| !((saved.parent, saved.node) == (parent, node) && saved.key == key));
    }

    /// Frees every page asleep, with its child pages: each is saved
    /// first when its type is listed (`Program::restorable`,
    /// `Restorable::save`), then hears `left`.
    ///
    /// Needed when the OS says memory is short: a page nobody sees is
    /// the first thing to give back. Its box makes it again at its next
    /// `show_child_page`, from what was saved, or with that call's
    /// closure. The pages opened over it are gone. Those under a page that
    /// shows stay, as the pages under it on the back stack do.
    fn free_pages_asleep(&mut self) {
        if self.sleeper_count == 0 {
            return;
        }
        // The last page opened first: each is asleep with nothing over it.
        while let Some(id) = self.child_order.iter().copied().find(|id| is_set(&self.is_asleep, *id) && self.page_over(*id).is_none()) {
            if self.first_page_under(id) != id {
                self.call_with_every_child(id, |page, host| page.left(host));
                self.free(id);
                continue;
            }
            let (parent, node): (PageId, NodeId) = self.parent_of[id.index()].expect("a page asleep is a child page");
            let key: ItemKey = self.kept_key.get(id.index()).cloned().flatten().expect("a page asleep is kept under a key");
            let saved: Option<SavedAsleep> = self.objects[id.index()].as_ref().and_then(|object| {
                let page_type: TypeId = object.page_type();
                let restorer: &Restorer<A> = self.restorers.iter().find(|restorer| restorer.page_type == page_type)?;
                let host: SaveHost<'_, A> = SaveHost { app: &self.app, ui: self.stack.get(id), device: DeviceRef { facts: &self.facts, page: id } };
                Some(SavedAsleep { parent, node, key: key.clone(), page_type, saved: call_project(None, || (restorer.save)(object.page(), &host))? })
            });
            self.saved_asleep.retain(|saved| !((saved.parent, saved.node) == (parent, node) && saved.key == key));
            self.saved_asleep.extend(saved);
            self.call_with_every_child(id, |page, host| page.left(host));
            self.free(id);
        }
    }

    /// True when a press at `at` cannot reach child page `id`: a
    /// node of its parent page that takes input there is painted over
    /// the box `id` is in, or that box is not drawn. Asked of each
    /// parent up to the page on the back stack.
    ///
    /// Needed because a child page is drawn at its box's place in the
    /// parent's file: a button the file writes after the box shows over
    /// the child page, so a press on it is the button's.
    ///
    /// `hit`: what takes a press there (`PageUi::hit`), or a turn of the wheel
    /// (`PageUi::hit_by_wheel`).
    ///
    /// Nothing of the pages around a page lies in the windows its panes have:
    /// a point there reaches the page also while its own box is not drawn, as a
    /// project's behind another tab.
    fn is_child_covered_at(&self, id: PageId, at: PointEpx, hit: fn(&PageUi, PointEpx) -> Option<NodeId>) -> bool {
        if self.is_in_pane_window_of(id, at) {
            return false;
        }
        // Kept behind the page its box shows, or in such a page and in no
        // pane window of it: nobody sees it there.
        if !self.windows.pages_behind.is_empty() && self.is_in_hidden_box(id) {
            return true;
        }
        let mut page: PageId = id;
        while let Some((parent, node)) = self.parent_of[page.index()] {
            if node == NO_NODE {
                return false; // kept off screen: no finger reaches it anyway
            }
            let parent_ui: &PageUi = self.stack.get(parent);
            let Some(box_run) = parent_ui.runtime.draw_run(&parent_ui.page, node) else { return true };
            if parent_ui.covers(at) {
                let hit: Option<NodeId> = hit(parent_ui, at);
                // A `Splitter` is taken beside its line, over the edge of the
                // pane a child page fills. Not over a child page that lies
                // on the panes.
                if hit.is_some_and(|hit| {
                    let look: &gogo_ui::Resolved = parent_ui.runtime.resolved();
                    parent_ui.page.nodes[hit].kind == gogo_ui::Kind::Splitter && look.placed_is_under(&parent_ui.page, node, look.placed_parent(&parent_ui.page, hit))
                }) {
                    return true;
                }
                let hit_run: Option<std::ops::Range<usize>> = hit.and_then(|hit| parent_ui.runtime.draw_run(&parent_ui.page, hit));
                if hit_run.is_some_and(|hit_run| hit_run.start >= box_run.end) {
                    return true;
                }
            }
            if self.is_in_pane_window_of(parent, at) {
                return false;
            }
            page = parent;
        }
        false
    }

    /// Child page shown in box `node` of page `parent`: not one the box
    /// keeps asleep or behind (`put_behind`), nor one another page was
    /// opened over.
    pub(crate) fn child_at(&self, parent: PageId, node: NodeId) -> Option<PageId> {
        self.child_order.iter().copied().find(|id| self.parent_of[id.index()] == Some((parent, node)) && !is_set(&self.is_asleep, *id) && !is_set(&self.is_passed, *id) && !self.is_behind(*id))
    }

    /// Puts `id` on top of draw order, then its child pages, in the
    /// order set. Not a page its box keeps asleep, and not one that
    /// waits for the exit of the page it opens over: that one shows
    /// once it starts (`end_ways` orders the pages again then).
    fn order_top_with_children(&mut self, id: PageId) {
        self.stack.order_top(id);
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if !self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) || is_set(&self.is_asleep, child) {
                continue;
            }
            if self.is_waiting_to_enter(child, None) {
                self.order_remove_with_children(child);
            } else {
                self.order_top_with_children(child);
            }
        }
    }

    /// Takes `id` out of draw order, with its child pages.
    fn order_remove_with_children(&mut self, id: PageId) {
        self.stack.order_remove(id);
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) {
                self.order_remove_with_children(child);
            }
        }
    }

    /// Calls `f` with page `id`, then with its child pages. Not with a
    /// page its box keeps asleep: it heard `covered` as it went asleep,
    /// and hears `show` when its box shows it again.
    fn call_with_children(&mut self, id: PageId, f: fn(&mut dyn PageObject<A>, &mut Host<'_, A>)) {
        self.call(id, f);
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) && !is_set(&self.is_asleep, child) {
                self.call_with_children(child, f);
            }
        }
    }

    /// Calls `f` with page `id`, then with every child page of it, the
    /// ones asleep too.
    ///
    /// Needed for `left`: it is each page's last call with `host`.
    fn call_with_every_child(&mut self, id: PageId, f: fn(&mut dyn PageObject<A>, &mut Host<'_, A>)) {
        self.call(id, f);
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) {
                self.call_with_every_child(child, f);
            }
        }
    }

    /// Tells each Dock under a press at `at` which of its panes is in use,
    /// and hands its page the Dock's `change` when that pane is another
    /// now. `taker`: the page that takes the press.
    ///
    /// Needed because a press in a pane is often not its page's: a page
    /// shown in the pane takes it, or none does (a press on plain words).
    /// Ctrl+W after it must close that pane and no other, and a list of
    /// files that follows the pane in use must hear of it.
    fn note_dock_use(&mut self, at: PointEpx, taker: Option<PageId>) {
        let mut told: Vec<(PageId, EventList)> = Vec::new();
        let mut taken_by: Option<PageId> = None;
        for place in (0..self.stack.order.len()).rev() {
            let id: PageId = self.stack.order[place];
            let is_passed: bool = match taken_by {
                Some(taker) => !self.is_page_around(id, taker),
                None => self.parent_of[id.index()].is_some() && self.is_child_covered_at(id, at, PageUi::hit),
            };
            if is_passed || self.is_leaving(id) || !self.stack.get(id).covers(at) {
                continue;
            }
            let on_page: PointEpx = self.stack.get(id).to_page(at);
            let PageUi { page, runtime, kept, input, is_modal, .. } = self.stack.get_mut(id);
            if !page.docks.is_empty() && let Some(node) = gogo_ui::hit(page, kept.frame(), on_page, true) {
                let events: EventList = input.note_dock_use(page, runtime, node);
                if !events.is_empty() {
                    told.push((id, events));
                }
            }
            if taken_by.is_none() && (taker == Some(id) || *is_modal) {
                taken_by = Some(id);
            }
        }
        for (id, events) in told {
            self.hand_events(id, &events);
        }
    }

    /// Whether page `id` shows in a pane of a `Dock` that is not the pane in
    /// use, however deep (`gogo_ui::Runtime::is_in_pane_not_in_use`).
    ///
    /// Needed for what no page with the keyboard takes: of two pages side by
    /// side, the person means the one they pressed in last.
    pub(crate) fn is_beside_pane_in_use(&self, id: PageId) -> bool {
        let mut at: PageId = id;
        while let Some((parent, node)) = self.parent_of[at.index()] {
            let page: &PageUi = self.stack.get(parent);
            if node != NO_NODE && page.runtime.is_in_pane_not_in_use(&page.page, node) {
                return true;
            }
            at = parent;
        }
        false
    }

    /// Whether `id` holds the child page `child`, however deep.
    fn is_page_around(&self, id: PageId, child: PageId) -> bool {
        let mut at: PageId = child;
        while let Some((parent, _)) = self.parent_of[at.index()] {
            if parent == id {
                return true;
            }
            at = parent;
        }
        false
    }

    /// Topmost drawn page that takes a press at `at`.
    fn page_that_takes(&self, at: PointEpx) -> Option<PageId> {
        self.topmost_at(at, |page| page.hit(at).is_some() || page.is_modal)
    }

    /// Topmost drawn page under `at` that `takes` says yes to.
    fn topmost_at(&self, at: PointEpx, takes: impl Fn(&PageUi) -> bool) -> Option<PageId> {
        self.stack.order.iter().rev().copied().find(|id| {
            if self.is_leaving(*id) {
                return false;
            }
            let page: &PageUi = self.stack.get(*id);
            page.covers(at) && takes(page) && !(self.parent_of[id.index()].is_some() && self.is_child_covered_at(*id, at, PageUi::hit))
        })
    }

    /// The page the press `touch`, which no page holds yet, belongs to.
    ///
    /// Needed apart from `page_that_takes` for the menus: while a `Menu` is
    /// open, a press anywhere is its page's, which closes it; and a press
    /// that can open one belongs to the page that has it, also on plain words.
    fn taker_of_press(&mut self, touch: &Touch) -> Option<PageId> {
        let is_mouse: bool = touch.id == MOUSE_ID;
        let is_primary: bool = !is_mouse || touch.buttons.has(Buttons::PRIMARY);
        if let Some(menu_page) = self.page_with_menu() {
            if is_primary || self.page_that_takes(touch.at) == Some(menu_page) {
                return Some(menu_page);
            }
            // Another page may open its own there.
            self.close_menu();
        }
        if is_mouse && !touch.buttons.has(Buttons::SECONDARY) {
            return self.page_that_takes(touch.at);
        }
        self.topmost_at(touch.at, |page| page.hit(touch.at).is_some() || page.is_modal || page.opens_menu_at(touch.at))
    }

    /// Press and lift at middle of `node` of page on screen, 0.05 s apart;
    /// on a `Run`, at middle of its words' first line.
    ///
    /// Needed so a test says "tap second row" or "tap the terms link",
    /// not where the row or the words happen to sit.
    ///
    /// WARNING: on a `Run` that cannot be pressed (no `on:activate=` and
    /// no `url=`) it stops the program: its words have no place kept.
    pub fn tap(&mut self, node: impl NodeName, t: f64) {
        let node: NodeId = node.node();
        let ui: &PageUi = self.ui();
        let layout = ui.layout().expect("`Program::tap` needs a frame first: the page on screen was never laid out");
        let at: PointEpx = if ui.page.nodes[node.index()].kind == gogo_ui::Kind::Run {
            let place = ui.kept.frame().look().tap_places.iter().find(|place| place.tap == Some(gogo_ui::Tap::Run(node))).expect("`Program::tap` on a `Run` needs one with `on:activate=` or `url=`");
            let label: RectEpx = layout.rect(place.label);
            PointEpx { x: label.x + place.rect.x + place.rect.w / 2.0, y: label.y + place.rect.y + place.rect.h / 2.0 }
        } else {
            layout.rect(node).center()
        };
        self.touch(Phase::Down, at, t);
        self.touch(Phase::Up, at, t + 0.05);
    }

    /// Press and lift at the middle of the first line of the words of the
    /// link `link` code wrote on the Label `label` (`RichText::push_link`),
    /// 0.05 s apart.
    ///
    /// Needed so a test says "tap the retry link", not where its words
    /// happen to sit.
    ///
    /// WARNING: stops the program when the Label's frame holds no words
    /// of that link.
    pub fn tap_link(&mut self, label: impl NodeName, link: gogo_ui::LinkId, t: f64) {
        let label: NodeId = label.node();
        let ui: &PageUi = self.ui();
        let layout = ui.layout().expect("`Program::tap_link` needs a frame first: the page on screen was never laid out");
        let place = ui.kept.frame().look().tap_places.iter().find(|place| place.label == label && place.tap == Some(gogo_ui::Tap::Link(link))).expect("`Program::tap_link` needs a link the Label's rich text holds (`RichText::push_link`)");
        let rect: RectEpx = layout.rect(label);
        let at: PointEpx = PointEpx { x: rect.x + place.rect.x + place.rect.w / 2.0, y: rect.y + place.rect.y + place.rect.h / 2.0 };
        self.touch(Phase::Down, at, t);
        self.touch(Phase::Up, at, t + 0.05);
    }

    /// Press and lift at the middle of the Check of task `index` of the
    /// Markdown on `text`, a Label or a Document (`- [ ]`), 0.05 s apart.
    ///
    /// Needed so a test says "tick the second task", not where its Check
    /// happens to sit.
    ///
    /// WARNING: stops the program when the task shows no Check: no such
    /// task, or a Document's task out of view.
    pub fn tap_task(&mut self, text: impl NodeName, index: u32, t: f64) {
        let ui: &PageUi = self.ui();
        let layout = ui.layout().expect("`Program::tap_task` needs a frame first: the page on screen was never laid out");
        let check: NodeId = ui.runtime.task_check(text, index).expect("`Program::tap_task` needs a task whose Check shows: scroll a Document's task into view first");
        let at: PointEpx = layout.rect(check).center();
        self.touch(Phase::Down, at, t);
        self.touch(Phase::Up, at, t + 0.05);
    }

    /// Mouse moved with no button held: node under it shows its `when
    /// hovered` look.
    ///
    /// Returns false when no page is under the mouse (as a touch there
    /// would go on to the host): host with pages of its own under the
    /// program's hands them the move.
    pub fn hover(&mut self, at: PointEpx) -> bool {
        self.hover_sample(Touch::mouse(Phase::Move, at, 0.0, Buttons::NONE))
    }

    /// `hover` with the whole sample: a pen above the screen, keys held.
    /// A box with `on:hover=` under the pointer hears it; the box it was
    /// over before hears that it left. `sample.phase` is not read.
    ///
    /// Returns false when no page is under the pointer.
    pub fn hover_sample(&mut self, sample: Touch) -> bool {
        door!(self.hover_sample_body(sample: Touch) -> bool)
    }

    fn hover_sample_body(&mut self, sample: Touch) -> bool {
        if sample.id == MOUSE_ID {
            self.note_mouse(sample.at);
        }
        if !self.stack.get(self.top()).kept.is_laid_out() {
            return false;
        }
        // Nothing beside an open Menu is lit, on any page.
        // Nor is anything while the mouse drags a pane: a press there is none.
        let under_mouse: Option<PageId> = if self.is_pane_dragged() { None } else { self.page_with_menu().or_else(|| self.page_that_takes(sample.at)) };
        let mut heard: Vec<(PageId, Event)> = std::mem::take(&mut self.window.hover_events);
        self.stack.hover(under_mouse, sample, &mut heard);
        self.hand_hover_events(heard);
        under_mouse.is_some()
    }

    /// The cursor the mouse shows where it is: the system's hand over a
    /// link's words, its resize arrows over a `Splitter`, else its arrow.
    /// It follows `mouse_moved`, `hover`
    /// and `unhover`.
    ///
    /// Needed by a host with a window of its own: it shows the system's
    /// cursor of this shape. `start`'s window does.
    pub fn mouse_cursor(&self) -> gogo_ui::MouseCursor {
        if self.pane_drag.is_some() { gogo_ui::MouseCursor::Arrow } else { self.stack.mouse_cursor() }
    }

    /// Keeps where the mouse is, as a sample of it said.
    fn note_mouse(&mut self, at: PointEpx) {
        self.window.mouse_at = at;
        self.facts.window.mouse_at = Some(at);
    }

    /// Mouse left the window: nothing is hovered. A box with `on:hover=`
    /// it was over hears that it left.
    pub fn unhover(&mut self) {
        door!(self.unhover_body())
    }

    fn unhover_body(&mut self) {
        self.facts.window.mouse_at = None;
        let mut heard: Vec<(PageId, Event)> = std::mem::take(&mut self.window.hover_events);
        self.stack.unhover(&mut heard);
        self.hand_hover_events(heard);
    }

    /// Hands each page its `on:hover=` events, and keeps `heard`'s
    /// memory for the next mouse move.
    fn hand_hover_events(&mut self, mut heard: Vec<(PageId, Event)>) {
        for (id, event) in heard.drain(..) {
            self.hand_events(id, &[event]);
        }
        self.window.hover_events = heard;
    }

    /// One key press, for control that has the keyboard.
    pub fn key(&mut self, key: Key, mods: Mods) {
        door!(self.key_body(key: Key, mods: Mods))
    }

    fn key_body(&mut self, key: Key, mods: Mods) {
        self.facts.last_input_secs = self.facts.now_secs;
        self.window.pressed_at = None;
        let top: PageId = self.top();
        if !self.stack.get(top).kept.is_laid_out() {
            return;
        }
        if self.menu_key(key, mods) {
            return;
        }
        // Before a shortcut and a Surface: what is under the mouse goes back to
        // its size as written.
        if key == Key::Char('0') && mods == Mods::CTRL && self.facts.window.mouse_at.is_some_and(|at| self.zoom(at, ZoomBy::Reset)) {
            return;
        }
        // A Surface with `on:key=` hears it, but for the way to another tab.
        let is_the_surfaces: bool = self.takes_every_key() && !gogo_ui::Input::is_walk_of_tabs(key, mods);
        let taken: Option<(PageId, EventList)> = if gogo_ui::Input::is_tabs_key(key, mods) && !is_the_surfaces { self.tabs_key(key, mods) } else { None };
        if taken.is_none() && !is_the_surfaces && self.shortcut(key, mods) {
            return;
        }
        let Some((id, events)) = taken.or_else(|| self.stack.key(key, mods, &self.assets)) else { return };
        // One at a time: what a page asked for at an event is carried
        // out before it hears the next.
        for event in &events {
            self.hand_events(id, std::slice::from_ref(event));
        }
    }

    /// Whether the keyboard is on a `Surface` with `on:key=`, whose page
    /// hears every key (`gogo_ui::Input::takes_every_key`).
    ///
    /// Needed by a host that has uses of its own for some keys (Escape goes
    /// back, Ctrl+V pastes into a field): it hands them to `key` instead.
    pub fn takes_every_key(&self) -> bool {
        door!(&self.takes_every_key_body() -> bool)
    }

    fn takes_every_key_body(&self) -> bool {
        self.stack.focused().is_some_and(|id| {
            let page: &PageUi = self.stack.get(id);
            page.input.takes_every_key(&page.page)
        })
    }

    /// Offers a key held with Ctrl or Alt, or a function key (F12), to the
    /// pages as a shortcut (`Page::shortcut`): the page that has the keyboard
    /// first, then each page that holds it, out to the first one. With the
    /// keyboard on no page, the topmost page drawn starts, of those in a
    /// `Dock` the one in its pane in use; when that is a layer (a toast), the
    /// next one under it, down to the page on screen.
    ///
    /// Needed before the control that has the keyboard hears the key: a
    /// press in a text gives the text the keyboard, and Ctrl+F there is
    /// its page's.
    ///
    /// Returns whether a page took it. Another key with neither Ctrl nor Alt
    /// asks no page, but for one that the page with the keyboard hears first
    /// (`offer_first`).
    pub fn shortcut(&mut self, key: Key, mods: Mods) -> bool {
        door!(self.shortcut_body(key: Key, mods: Mods) -> bool)
    }

    fn shortcut_body(&mut self, key: Key, mods: Mods) -> bool {
        let is_offered: bool = self.stack.focused().is_some_and(|id| self.stack.get(id).does_hear_first(key, mods));
        if is_offered && self.offer_first(key, mods) {
            return true;
        }
        if !(mods.ctrl || mods.alt || matches!(key, Key::F(_))) {
            return false;
        }
        if let Some(focused) = self.stack.focused() {
            // The page that heard it first is not asked again.
            let from: Option<PageId> = if is_offered { self.parent_of[focused.index()].map(|(parent, _)| parent) } else { Some(focused) };
            return from.is_some_and(|from| self.shortcut_from(from, key, mods).is_none());
        }
        for place in (0..self.stack.order.len()).rev() {
            let id: PageId = self.stack.order[place];
            if is_set(&self.is_asleep, id) || !self.stack.get(id).kept.is_laid_out() || self.is_beside_pane_in_use(id) {
                continue;
            }
            match self.shortcut_from(id, key, mods) {
                None => return true,
                Some(outermost) if outermost == self.top() => return false,
                Some(_) => {}
            }
        }
        false
    }

    /// Offers a key to the page that has the keyboard, when it asked to hear
    /// that one before its control (`PageUi::hear_first`,
    /// `PageUi::hear_every_key_first`).
    ///
    /// Needed apart from `shortcut` for the keys the loop has a use for itself:
    /// Ctrl+C copies, and asks no page for a shortcut.
    ///
    /// Returns whether the page took it.
    pub(crate) fn offer_first(&mut self, key: Key, mods: Mods) -> bool {
        let Some(id) = self.stack.focused().filter(|id| self.stack.get(*id).does_hear_first(key, mods)) else { return false };
        let is_taken: bool = self.call(id, |page, host| page.shortcut(host, key, mods));
        self.carry_out_requests();
        is_taken
    }

    /// Offers a shortcut to page `id`, then to each page that holds it.
    ///
    /// Returns the outermost one when none took it, or `None`: one did.
    fn shortcut_from(&mut self, mut id: PageId, key: Key, mods: Mods) -> Option<PageId> {
        loop {
            if self.call(id, |page, host| page.shortcut(host, key, mods)) {
                self.carry_out_requests();
                return None;
            }
            match self.parent_of[id.index()] {
                Some((parent, _)) => id = parent,
                None => return Some(id),
            }
        }
    }

    /// Hands a `Tabs`' key (Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+W:
    /// `Input::is_tabs_key`) to the topmost drawn page that has a
    /// `Tabs`, whichever page has the keyboard.
    ///
    /// Needed because a page shown in a tab has the keyboard, and the
    /// `Tabs` is on the page that holds it: handed to the page with the
    /// keyboard alone, Ctrl+Tab did nothing while a field of a tab's
    /// page was typed in.
    ///
    /// A child page is drawn over the page that holds it, so an inner
    /// `Tabs` is asked before an outer one. Pages under a page of the
    /// back stack that takes every touch (a dialog, a fullscreen page)
    /// are not asked. Nor is a page in a pane of a `Dock` that is not in use
    /// (`is_beside_pane_in_use`): Ctrl+W closes a file of the project the
    /// person is in, not one of the project beside it.
    ///
    /// Returns the page that took the key and its events, or `None`
    /// when no page asked has a `Tabs`.
    fn tabs_key(&mut self, key: Key, mods: Mods) -> Option<(PageId, EventList)> {
        for place in (0..self.stack.order.len()).rev() {
            let id: PageId = self.stack.order[place];
            let is_on_back_stack: bool = self.parent_of[id.index()].is_none() && !self.window.layers.contains(&id);
            if self.is_beside_pane_in_use(id) {
                continue;
            }
            let page: &mut PageUi = self.stack.get_mut(id);
            if page.kept.is_laid_out() && let Some(events) = page.input.tabs_key(&page.page, &mut page.runtime, key, mods) {
                return Some((id, events));
            }
            if is_on_back_stack && page.is_modal {
                return None;
            }
        }
        None
    }

    /// Mouse wheel turned by `notches` at `at`. Positive count:
    /// turn away from user.
    ///
    /// Turn goes to topmost drawn page that has something for it under
    /// the mouse: a control, a `Scroll`, a `List`. Page that takes
    /// every touch (`Page::TAKES_EVERY_TOUCH`) keeps a turn it has
    /// nothing for: pages under a dialog do not scroll.
    ///
    /// Returns false when no page took the turn, and then none moved:
    /// host with something of its own under the program's pages hands
    /// that the turn.
    ///
    /// A page in a box that has nothing to turn there leaves it to what the
    /// box is in: a `Scroll` around a page.
    ///
    /// With Ctrl held it zooms what is under the mouse (`zoom`), and turns as
    /// ever where nothing there does.
    ///
    /// `mods`: keys held. A box with `on:wheel=` gets them with the turn.
    pub fn wheel(&mut self, at: PointEpx, notches: f32, mods: Mods) -> bool {
        door!(self.wheel_body(at: PointEpx, notches: f32, mods: Mods) -> bool)
    }

    fn wheel_body(&mut self, at: PointEpx, notches: f32, mods: Mods) -> bool {
        self.facts.last_input_secs = self.facts.now_secs;
        if self.window.captured.is_some() {
            self.hand_to_captured(CapturedMouse::Wheel { notches }, 0.0, mods);
            return true;
        }
        if let Some(id) = self.page_with_menu() {
            self.stack.get_mut(id).wheel_in_menu(at, notches);
            return true;
        }
        if mods == Mods::CTRL && self.zoom(at, ZoomBy::Notches(notches)) {
            return true;
        }
        self.turn_pages(at, |page_ui| page_ui.turn(at, notches, mods))
    }

    /// Two fingers on a touchpad go left or right with the mouse at `at`, or a
    /// wheel tilts: the nearest box there that pans sideways goes `notches`
    /// along, above 0 to what is at its left. A box with `on:wheel=` hears
    /// nothing of it.
    ///
    /// Returns whether a page took it, as `wheel` does.
    pub fn scroll_sideways(&mut self, at: PointEpx, notches: f32) -> bool {
        door!(self.scroll_sideways_body(at: PointEpx, notches: f32) -> bool)
    }

    fn scroll_sideways_body(&mut self, at: PointEpx, notches: f32) -> bool {
        self.facts.last_input_secs = self.facts.now_secs;
        if self.window.captured.is_some() || self.page_with_menu().is_some() {
            return true;
        }
        self.turn_pages(at, |page_ui| page_ui.scroll_sideways(at, notches).then(EventList::new))
    }

    /// Hands a turn at `at` to the pages under it, the topmost first, until one
    /// has something for it: `turn` returns its events then.
    ///
    /// Returns whether a page took it (`wheel`).
    fn turn_pages(&mut self, at: PointEpx, mut turn: impl FnMut(&mut PageUi) -> Option<EventList>) -> bool {
        let mut around: Option<PageId> = None;
        for i in (0..self.stack.order.len()).rev() {
            let id: PageId = self.stack.order[i];
            if around.is_some_and(|around| around != id) || !self.gets_wheel(id, at) {
                continue;
            }
            let page_ui: &mut PageUi = self.stack.get_mut(id);
            if let Some(events) = turn(page_ui) {
                self.hand_events(id, &events);
                return true;
            }
            let is_kept: bool = around.is_some() || page_ui.is_modal || page_ui.takes_press_at(at);
            if is_kept {
                let Some(parent) = self.page_around(id) else { return true };
                around = Some(parent);
            }
        }
        around.is_some()
    }

    /// The page whose box page `id` shows in. `None`: it is in no box.
    ///
    /// Needed where a page keeps the mouse to itself and has no use for it (a
    /// turn of the wheel over a button): no page under it gets it, but the page
    /// it is a part of may have one.
    fn page_around(&self, id: PageId) -> Option<PageId> {
        self.parent_of[id.index()].map(|(parent, _)| parent)
    }

    /// The person zooms with the mouse at `at`: the box there with an `on:zoom=`
    /// line hears it, on the topmost page that has one. A page shown in a box of
    /// another comes first, and then that one.
    ///
    /// Called by `wheel` with Ctrl held and by `key` for Ctrl+0; a host calls it
    /// for two fingers on a touchpad (`ZoomBy::Factor`).
    ///
    /// Returns false where nothing zooms.
    pub fn zoom(&mut self, at: PointEpx, by: ZoomBy) -> bool {
        door!(self.zoom_body(at: PointEpx, by: ZoomBy) -> bool)
    }

    fn zoom_body(&mut self, at: PointEpx, by: ZoomBy) -> bool {
        let mut around: Option<PageId> = None;
        for i in (0..self.stack.order.len()).rev() {
            let id: PageId = self.stack.order[i];
            if around.is_some_and(|around| around != id) || !self.gets_wheel(id, at) {
                continue;
            }
            let page_ui: &mut PageUi = self.stack.get_mut(id);
            let is_modal: bool = page_ui.is_modal;
            if let Some(events) = page_ui.zoom(at, by) {
                self.hand_events(id, &events);
                return true;
            }
            if around.is_some() || is_modal {
                let Some(parent) = self.page_around(id) else { return false };
                around = Some(parent);
            }
        }
        false
    }

    /// Opens `page` over page on screen, as `Nav::go` from a page does.
    ///
    /// Needed for what opens a page from outside a page: a host that got
    /// a file to show, a test.
    pub fn go<P: IntoPage<A, Kind>, Kind>(&mut self, page: P) {
        self.carry_out(Request::Go { page: page.into_page_object().0, asker: None });
    }

    /// Lists `P` among the pages that come back after the OS ended the
    /// program (`Restorable`): `program.restorable::<EditPage, _>()`.
    /// Call it once per such page, at start, before `restore_pages`.
    ///
    /// Needed because Rust cannot find every type that writes a trait.
    /// A page not listed does not come back, and the pages over it do
    /// not either; a debug build says so in its log when it saves them.
    pub fn restorable<P: Restorable<A> + IntoPage<A, Kind>, Kind>(&mut self) {
        if !self.restorers.iter().any(|restorer| restorer.page_type == TypeId::of::<P>()) {
            self.restorers.push(Restorer::of::<P, Kind>());
        }
    }

    /// What the back stack's pages keep (`Restorable::save`), from the
    /// one over the first page up, and which page waits for a photo:
    /// for `restore_pages` at a start after the OS ended the program.
    ///
    /// Needed when the OS sends the program away (a phone's home key, the
    /// gallery opening): from then on it may end the program at any
    /// time, with no call before.
    ///
    /// The first page is not saved: it is made at every start. The
    /// saved pages end under the first page that is not listed
    /// (`restorable`); pages on their way out, child pages, layers and
    /// the backdrop page are not saved.
    ///
    /// WARNING: allocates the JSON: call it when the program is sent
    /// away, never each frame.
    pub fn save_pages(&self) -> SavedPages {
        door!(&self.save_pages_body() -> SavedPages)
    }

    fn save_pages_body(&self) -> SavedPages {
        let mut pages: Vec<SavedPage> = Vec::new();
        for &id in self.window.back_stack.iter().skip(1) {
            let Some(object) = self.objects[id.index()].as_ref() else { break };
            let page_type: TypeId = object.page_type();
            let Some(restorer) = self.restorers.iter().find(|restorer| restorer.page_type == page_type) else {
                #[cfg(debug_assertions)]
                eprintln!("page `{}` does not come back after the OS ends the program, nor do the pages over it: it is not listed (`Program::restorable`)", object.page_type_name());
                break;
            };
            let host: SaveHost<'_, A> = SaveHost { app: &self.app, ui: self.stack.get(id), device: DeviceRef { facts: &self.facts, page: id } };
            let Some(saved) = call_project(None, || (restorer.save)(object.page(), &host)) else {
                #[cfg(debug_assertions)]
                eprintln!("page `{}` does not come back after the OS ends the program, nor do the pages over it: what it keeps (`Restorable::Saved`) cannot be written as JSON", object.page_type_name());
                break;
            };
            pages.push(SavedPage { page: restorer.name.to_string(), saved });
        }
        let waiting_at = |waiting: Option<PageId>| -> Option<WaitingAsk> {
            let place: usize = self.window.back_stack.iter().position(|on_stack| Some(*on_stack) == waiting)?;
            (place <= pages.len()).then_some(WaitingAsk { place })
        };
        let (waiting, waiting_save) = (waiting_at(self.platform_asks.waiting_photo), waiting_at(self.platform_asks.waiting_save));
        SavedPages(serde_json::to_string(&SavedFile { pages, waiting, waiting_save }).expect("saved pages are JSON values already"))
    }

    /// Makes again the pages `saved` holds (`save_pages`), over the page
    /// on screen, bottom first: each is in place at once, with no slide,
    /// and the top one is on screen. A page that waited for a photo
    /// waits again: `image_picked` hands it the answer.
    ///
    /// Needed at a start after the OS ended the program: the user comes
    /// back to the pages they left. A page that waited for a save's answer
    /// waits again: `image_saved` hands it the answer. Call it before the
    /// first frame, with
    /// the first page alone on the back stack, once `app` holds what the
    /// pages need to be made.
    ///
    /// Stops at a page that is not listed (`restorable`), whose JSON does
    /// not fit its `Saved`, or that cannot come back (`Restorable::restore`
    /// returns `None`): the pages over it do not come back.
    ///
    /// Returns count of pages made again. 0 for a file that is no saved
    /// pages.
    pub fn restore_pages(&mut self, saved: &SavedPages) -> usize {
        door!(self.restore_pages_body(saved: &SavedPages) -> usize)
    }

    fn restore_pages_body(&mut self, saved: &SavedPages) -> usize {
        let Ok(file) = serde_json::from_str::<SavedFile>(saved.as_json()) else { return 0 };
        let first_place: usize = self.window.back_stack.len() - 1;
        let mut count: usize = 0;
        for page in file.pages {
            let Some(restore) = self.restorers.iter().find(|restorer| restorer.name == page.page).map(|restorer| restorer.restore) else { break };
            let Some(object) = call_project(None, || restore(page.saved, &mut self.app)) else { break };
            self.open_over_top(object, Arrival::InPlace);
            // What its `loaded` and `show` asked (a child page, a
            // backdrop) is done before the next page comes over it. The
            // page does not arrive: only the top one does.
            self.carry_out_asked();
            count += 1;
        }
        let page_at = |waiting: Option<WaitingAsk>| -> Option<PageId> {
            let waiting: WaitingAsk = waiting.filter(|waiting| waiting.place <= count)?;
            Some(self.window.back_stack[if waiting.place == 0 { 0 } else { first_place + waiting.place }])
        };
        let (photo, save) = (page_at(file.waiting), page_at(file.waiting_save));
        self.platform_asks.waiting_photo = photo.or(self.platform_asks.waiting_photo);
        self.platform_asks.waiting_save = save.or(self.platform_asks.waiting_save);
        self.carry_out_requests();
        count
    }

    /// The oldest ask of a page that the host has not taken yet
    /// (`Host::platform`): open the gallery, save a picture, open a link,
    /// and so on. `None`: no ask is left. The host carries it out, and
    /// hands a photo to `image_picked` and a save's answer to
    /// `image_saved`.
    ///
    /// Needed by the host that runs the program: a page reaches no
    /// device. A test answers asks in the same way, with no device.
    pub fn take_platform_ask(&mut self) -> Option<PlatformAsk> {
        self.take_platform_ask_of_window().map(|(ask, _)| ask)
    }

    /// `take_platform_ask`, with the window an ask is about: the window of
    /// the page that asked to close, minimize or maximize its window. The
    /// first window for any other ask.
    ///
    /// Needed by a host that shows more than one window.
    ///
    /// An ask to close the window of a page that stands in for one
    /// (`Nav::show_window` where the host shows one window alone) is carried
    /// out here, as a step back from that page, and not handed out.
    pub fn take_platform_ask_of_window(&mut self) -> Option<(PlatformAsk, WindowId)> {
        loop {
            let (ask, asker): (PlatformAsk, PageId) = self.platform_asks.take()?;
            if asker == PageId::NONE {
                return Some((ask, WindowId::FIRST));
            }
            if matches!(ask, PlatformAsk::AskToCloseWindow | PlatformAsk::CloseWindow) && self.close_stand_in_of(asker) {
                continue;
            }
            return Some((ask, self.facts.window_id_of(asker)));
        }
    }

    /// The oldest thing a page asked to hear that the host has not
    /// taken yet (`Host::sound`). `None`: no ask is left.
    ///
    /// Needed by the host that runs the program: a page reaches no
    /// sound device. A test reads the asks in the same way.
    pub fn take_sound_ask(&mut self) -> Option<SoundAsk> {
        if self.sound_asks.to_take.is_empty() {
            return None;
        }
        Some(self.sound_asks.to_take.remove(0))
    }

    /// The oldest thing a page asked about the disk that the host has not
    /// taken yet (`Host::files`). `None`: no ask is left.
    ///
    /// Needed by the host that runs the program: a page reaches no
    /// watcher of the OS. A test reads the asks in the same way.
    pub fn take_files_ask(&mut self) -> Option<FilesAsk> {
        if self.files_asks.to_take.is_empty() {
            return None;
        }
        Some(self.files_asks.to_take.remove(0))
    }

    /// Tells each page that asked to hear of a folder
    /// (`Files::watch`) which of `changed` lie in it: its
    /// `Page::files_changed`.
    ///
    /// Needed by the host that watches the folders, and by a test, which
    /// says what changed with no watcher.
    ///
    /// Returns false when no page asked for a folder one of them lies
    /// in.
    pub fn files_changed(&mut self, changed: &[PathBuf]) -> bool {
        door!(self.files_changed_body(changed: &[PathBuf]) -> bool)
    }

    fn files_changed_body(&mut self, changed: &[PathBuf]) -> bool {
        let hearers: Vec<(PageId, Vec<PathBuf>)> = self.files_asks.hearers(changed);
        for (id, of_page) in &hearers {
            // A page told before may have freed this one.
            if self.objects.get(id.index()).is_some_and(|object| object.is_some()) {
                self.call(*id, |page, host| page.files_changed(host, of_page));
                self.carry_out_requests();
            }
        }
        !hearers.is_empty()
    }

    /// The oldest thing a page asked about the program's versions that the
    /// host has not taken yet (`Host::updates`). `None`: no ask is left.
    ///
    /// Needed by the host that runs the program: a page replaces no file. A
    /// test reads the asks in the same way.
    pub fn take_updates_ask(&mut self) -> Option<UpdatesAsk> {
        if self.updates.to_take.is_empty() {
            return None;
        }
        Some(self.updates.to_take.remove(0))
    }

    /// Says which new version waits for the person (`Updates::ready`), `None`
    /// for none: the pages see it from the next frame on.
    pub fn set_new_version(&mut self, new_version: Option<NewVersion>) {
        self.updates.ready = new_version;
    }

    /// Says why another version did not take this one's place
    /// (`Updates::problem`).
    pub fn set_update_problem(&mut self, why: String) {
        self.updates.problem = Some(why);
    }

    /// The music that plays: the last one a page asked for
    /// (`Sound::play_music`) and none stopped.
    ///
    /// Needed by a test: what plays is known with no sound device, the
    /// same every run.
    ///
    /// Returns `None` when no music plays.
    pub fn music(&self) -> Option<Music> {
        self.sound_asks.music
    }

    /// Queues `ask` for the device, as a page's ask through
    /// `Host::platform` is queued.
    ///
    /// Needed by the loop's own answer to a back no page used
    /// (`Hooks::back`), which comes from no page.
    #[cfg(feature = "window")]
    pub(crate) fn ask_device(&mut self, ask: PlatformAsk) {
        self.platform_asks.ask(ask);
    }

    /// Hands the page that asked for a photo (`Host::platform`) the
    /// user's answer: its `Page::image_picked`. `None`: the user picked
    /// none, or the device could not give it.
    ///
    /// Also after the OS ended the program while the gallery was open:
    /// the page came back (`restore_pages`) and waits again.
    ///
    /// Returns false when no page waits for a photo: none asked, or the
    /// page that asked is gone. The answer is then dropped.
    pub fn image_picked(&mut self, image: Option<PickedImage>) -> bool {
        door!(self.image_picked_body(image: Option<PickedImage>) -> bool)
    }

    fn image_picked_body(&mut self, image: Option<PickedImage>) -> bool {
        let Some(id) = self.platform_asks.waiting_photo.take() else { return false };
        if self.objects.get(id.index()).is_none_or(|object| object.is_none()) {
            return false;
        }
        self.call(id, |page, host| page.image_picked(host, image));
        self.carry_out_requests();
        true
    }

    /// Hands the page that asked to save a picture (`Host::platform`) how
    /// it went: its `Page::image_saved`.
    ///
    /// Also after the OS ended the program while the device's picker of a
    /// place was open: the page came back (`restore_pages`) and waits
    /// again.
    ///
    /// Returns false when no page waits for a save's answer: none asked,
    /// or the page that asked is gone. The answer is then dropped.
    pub fn image_saved(&mut self, saved: Result<SavedImage, SaveFailure>) -> bool {
        door!(self.image_saved_body(saved: Result<SavedImage, SaveFailure>) -> bool)
    }

    fn image_saved_body(&mut self, saved: Result<SavedImage, SaveFailure>) -> bool {
        let Some(id) = self.platform_asks.waiting_save.take() else { return false };
        if self.objects.get(id.index()).is_none_or(|object| object.is_none()) {
            return false;
        }
        self.call(id, |page, host| page.image_saved(host, saved));
        self.carry_out_requests();
        true
    }

    /// Hands the page that asked for a folder (`Platform::pick_folder`)
    /// the user's answer: its `Page::folder_picked`. `None`: the user
    /// picked none, or the device has no dialog for it.
    ///
    /// Needed by the host that runs the program, and by a test, which
    /// answers the ask with no dialog.
    ///
    /// Returns false when no page waits for a folder: none asked, or
    /// the page that asked is gone. The answer is then dropped.
    pub fn folder_picked(&mut self, folder: Option<PathBuf>) -> bool {
        door!(self.folder_picked_body(folder: Option<PathBuf>) -> bool)
    }

    fn folder_picked_body(&mut self, folder: Option<PathBuf>) -> bool {
        let Some(id) = self.platform_asks.waiting_folder.take() else { return false };
        if self.objects.get(id.index()).is_none_or(|object| object.is_none()) {
            return false;
        }
        self.call(id, |page, host| page.folder_picked(host, folder));
        self.carry_out_requests();
        true
    }

    /// Hands the page that asked for a file (`Platform::pick_file`) the
    /// user's answer: its `Page::file_picked`. As `folder_picked`.
    ///
    /// Returns false when no page waits for a file.
    pub fn file_picked(&mut self, file: Option<PathBuf>) -> bool {
        door!(self.file_picked_body(file: Option<PathBuf>) -> bool)
    }

    fn file_picked_body(&mut self, file: Option<PathBuf>) -> bool {
        let Some(id) = self.platform_asks.waiting_file.take() else { return false };
        if self.objects.get(id.index()).is_none_or(|object| object.is_none()) {
            return false;
        }
        self.call(id, |page, host| page.file_picked(host, file));
        self.carry_out_requests();
        true
    }

    /// Hands the page that asked for the clipboard's text
    /// (`Platform::paste_text`) what is on it: its `Page::text_pasted`. As
    /// `folder_picked`.
    ///
    /// Returns false when no page waits for it.
    pub fn text_pasted(&mut self, text: Option<String>) -> bool {
        door!(self.text_pasted_body(text: Option<String>) -> bool)
    }

    fn text_pasted_body(&mut self, text: Option<String>) -> bool {
        let Some(id) = self.platform_asks.waiting_text.take() else { return false };
        if self.objects.get(id.index()).is_none_or(|object| object.is_none()) {
            return false;
        }
        self.call(id, |page, host| page.text_pasted(host, text));
        self.carry_out_requests();
        true
    }

    /// True while a page waits for a folder or a file
    /// (`Platform::pick_folder`, `Platform::pick_file`): the device's
    /// dialog is open.
    ///
    /// Needed by a host that sleeps until the user acts and has no way
    /// to be woken when the dialog closes: it must keep checking.
    pub fn is_waiting_for_path(&self) -> bool {
        self.platform_asks.waiting_folder.is_some() || self.platform_asks.waiting_file.is_some()
    }

    /// True while a page waits for a photo (`Host::platform`): the
    /// device's gallery or camera is open, or it was when the OS ended
    /// the program.
    pub fn is_waiting_for_image(&self) -> bool {
        self.platform_asks.waiting_photo.is_some()
    }

    /// True while a page waits for any answer of the device: a photo, or
    /// how a save went.
    ///
    /// Needed by a host that sleeps until the user acts: an answer is not
    /// the user acting, so a host that waits for one must keep checking
    /// for it.
    pub fn is_waiting_for_answer(&self) -> bool {
        self.platform_asks.waiting_photo.is_some() || self.platform_asks.waiting_save.is_some()
    }

    /// Color of first page's root, as its file wrote it.
    ///
    /// Needed by a start on a PC: the window is filled with this color
    /// before its first frame (`window_color`).
    ///
    /// Returns None when first page's root has no opaque `background=`.
    #[cfg(feature = "window")]
    pub(crate) fn first_page_background(&self) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        self.window.back_stack.first().and_then(|&id| self.stack.get(id).root_background())
    }

    /// Page and field that hold the text caret: where an on-screen
    /// keyboard types. `None`: no field of a drawn page is being edited.
    /// Field of a page that another page covers does not count: user
    /// cannot see what a key would change.
    ///
    /// Needed by a host that shows a keyboard: up when this names a
    /// field, down on `None`, and its text read again (`ime_text`) when
    /// this names another field.
    pub fn caret_holder(&self) -> Option<(PageId, NodeId)> {
        self.stack.order.iter().rev().find_map(|id| self.stack.get(*id).runtime.caret.map(|caret| (*id, caret.0)))
    }

    /// Page that raised gogo's edit bar (cut, copy, paste) over one of
    /// its fields, and the field. A finger held still on a field raises
    /// it.
    ///
    /// Needed by a host that draws the bar: it reads field's rectangle
    /// and selection from `page_ui`.
    pub fn edit_bar_raised(&self) -> Option<(PageId, NodeId)> {
        self.stack.edit_bar_raised()
    }

    /// Takes the edit bar down on whichever page raised it.
    pub fn dismiss_edit_bar(&mut self) {
        self.stack.dismiss_edit_bar();
    }

    /// Live page `id`: its nodes, texts, rectangles. `None`: page was
    /// freed since `id` was handed out.
    pub fn page_ui(&self, id: PageId) -> Option<&PageUi> {
        if self.stack.contains(id) { Some(self.stack.get(id)) } else { None }
    }

    /// True while a node of a drawn page has the keyboard.
    ///
    /// Needed by a host with pages of its own beside the program's: a
    /// copy or a paste goes to whichever side has the keyboard.
    pub fn has_focus(&self) -> bool {
        self.stack.focused().is_some()
    }

    /// Text selected in field that has the keyboard: what a copy puts on
    /// the clipboard. gogo reads and writes no clipboard itself.
    pub fn selected_text(&self) -> Option<String> {
        self.stack.selected_text()
    }

    /// Cut: deletes text selected in field that has the keyboard, and
    /// hands its page the change.
    ///
    /// Returns the deleted text, for the clipboard. `None`: nothing was
    /// selected, nothing changed.
    pub fn cut_selected_text(&mut self) -> Option<String> {
        door!(self.cut_selected_text_body() -> Option<String>)
    }

    fn cut_selected_text_body(&mut self) -> Option<String> {
        self.settle_presses();
        let text: String = self.stack.selected_text()?;
        let id: PageId = self.stack.focused()?;
        let page: &mut PageUi = self.stack.get_mut(id);
        let events: EventList = page.input.delete_selection(&mut page.page, &mut page.runtime);
        self.hand_events(id, &events);
        Some(text)
    }

    /// Paste: writes `text` into field that has the keyboard, in place
    /// of its selection, and hands its page the change. Does nothing
    /// when no field has the keyboard.
    pub fn paste(&mut self, text: &str) {
        door!(self.paste_body(text: &str))
    }

    fn paste_body(&mut self, text: &str) {
        self.facts.last_input_secs = self.facts.now_secs;
        self.settle_presses();
        let Some(id) = self.stack.focused() else { return };
        let page: &mut PageUi = self.stack.get_mut(id);
        let events: EventList = page.input.paste(&mut page.page, &mut page.runtime, text);
        self.hand_events(id, &events);
    }

    /// Paste of a picture: hands it to the page whose field has the keyboard
    /// (`Page::picture_pasted`). Does nothing when no field has it.
    pub fn paste_picture(&mut self, picture: Picture) {
        door!(self.paste_picture_body(picture: Picture))
    }

    fn paste_picture_body(&mut self, picture: Picture) {
        self.facts.last_input_secs = self.facts.now_secs;
        self.settle_presses();
        let Some(id) = self.stack.focused() else { return };
        self.call(id, |page, host| page.picture_pasted(host, picture));
        self.carry_out_requests();
    }

    /// Hands `files` to a page (`Page::files_given`): to the topmost one drawn
    /// under `dropped_at`, a point of the window. `None`: they were pasted, or
    /// nobody knows where they were dropped, and the page whose field has the
    /// keyboard gets them.
    ///
    /// Returns whether a page took them.
    pub fn give_files(&mut self, files: &[PathBuf], dropped_at: Option<PointEpx>) -> bool {
        door!(self.give_files_body(files: &[PathBuf], dropped_at: Option<PointEpx>) -> bool)
    }

    fn give_files_body(&mut self, files: &[PathBuf], dropped_at: Option<PointEpx>) -> bool {
        self.facts.last_input_secs = self.facts.now_secs;
        self.settle_presses();
        let to: Option<PageId> = match dropped_at {
            Some(at) => self.stack.top_under(at),
            None => self.stack.focused(),
        };
        let Some(id) = to else { return false };
        let is_for_guest: bool = match dropped_at {
            Some(at) => self.stack.get(id).tell_guest_at(at, |at| ForGuest::Files { files: files.to_vec(), at: Some(at) }),
            None => self.tell_guest_with_keyboard(ForGuest::Files { files: files.to_vec(), at: None }),
        };
        if is_for_guest {
            return true;
        }
        let is_taken: bool = self.call(id, |page, host| page.files_given(host, files));
        self.carry_out_requests();
        is_taken
    }

    /// Puts the carets of a Document that is typed in where the last clicks
    /// were, when no frame did yet.
    ///
    /// Needed by a host before it reads `selected_text`: a click and a copy
    /// can come in one frame.
    pub fn settle_presses(&mut self) {
        self.stack.settle_presses(&self.assets);
    }

    /// Shows `text`, letters an input method has not decided on yet, at the
    /// caret of the field or the Document that is typed in, and hands its page
    /// the change (`gogo_ui::Input::compose`).
    ///
    /// Returns false when none has the keyboard: the host waits for the decided
    /// letters and hands them to `key`.
    pub fn compose(&mut self, text: &str) -> bool {
        door!(self.compose_body(text: &str) -> bool)
    }

    fn compose_body(&mut self, text: &str) -> bool {
        self.tell_guest_with_keyboard(ForGuest::Composing(text.to_string())) || self.change_by_input_method(text, gogo_ui::Input::compose)
    }

    /// Types `text` in place of the letters `compose` showed; empty when the
    /// person gave them up (`gogo_ui::Input::end_compose`).
    ///
    /// Returns false when nothing that is typed in has the keyboard.
    pub fn end_compose(&mut self, text: &str) -> bool {
        door!(self.end_compose_body(text: &str) -> bool)
    }

    fn end_compose_body(&mut self, text: &str) -> bool {
        self.tell_guest_with_keyboard(ForGuest::Composed(text.to_string())) || self.change_by_input_method(text, gogo_ui::Input::end_compose)
    }

    /// Hands `did` to the program that shows in a box with the keyboard
    /// (`inside::GuestBox`).
    ///
    /// Returns false when there is none.
    fn tell_guest_with_keyboard(&self, did: ForGuest) -> bool {
        let page: Option<&PageUi> = self.stack.focused().map(|id| self.stack.get(id));
        page.and_then(|page| page.guest_with_keyboard()).map(|(guest, _)| guest.push(did)).is_some()
    }

    /// What `compose` and `end_compose` do.
    fn change_by_input_method(&mut self, text: &str, change: fn(&mut gogo_ui::Input, &mut gogo_ui::Page, &mut gogo_ui::Runtime, &str) -> Option<EventList>) -> bool {
        self.facts.last_input_secs = self.facts.now_secs;
        self.settle_presses();
        let Some(id) = self.stack.focused() else { return false };
        let page: &mut PageUi = self.stack.get_mut(id);
        let Some(events) = change(&mut page.input, &mut page.page, &mut page.runtime, text) else { return false };
        self.hand_events(id, &events);
        true
    }

    /// Where the caret of the field or the Document that is typed in shows in
    /// the window, in epx; `None` when it is out of view, or none has the
    /// keyboard.
    ///
    /// Needed by a host whose OS shows a list of choices while letters are
    /// composed: it goes beside the caret.
    pub fn caret_box(&self) -> Option<RectEpx> {
        door!(&self.caret_box_body() -> Option<RectEpx>)
    }

    fn caret_box_body(&self) -> Option<RectEpx> {
        let page: &PageUi = self.stack.get(self.stack.focused()?);
        let caret: RectEpx = match page.guest_with_keyboard() {
            Some((guest, node)) => {
                let (caret, place): (RectEpx, RectEpx) = (guest.caret()?, page.kept.rects()[node.index()]);
                RectEpx { x: place.x + caret.x, y: place.y + caret.y, ..caret }
            }
            None => {
                let measure: crate::pages::PageMeasure<'_> = self.assets.page_measure(page.laid_out_px_per_epx());
                page.input.caret_box(&page.page, &page.runtime, page.kept.frame(), &measure)?
            }
        };
        let (from, to): (PointEpx, PointEpx) = (page.to_window(PointEpx { x: caret.x, y: caret.y }), page.to_window(PointEpx { x: caret.right(), y: caret.bottom() }));
        Some(RectEpx { x: from.x, y: from.y, w: to.x - from.x, h: to.y - from.y })
    }

    /// Selects all text of field that has the keyboard.
    pub fn select_all(&mut self) {
        self.stack.select_all_focused();
    }

    /// Text of field that holds the caret, with its selection as two
    /// character counts (start, end; equal: caret alone).
    ///
    /// Needed by an on-screen keyboard that edits whole text (Android):
    /// host seeds it from here when a field takes the caret, so
    /// backspace and autocorrect act on field's real text.
    pub fn ime_text(&self) -> Option<(String, usize, usize)> {
        let (id, _) = self.caret_holder()?;
        let page: &PageUi = self.stack.get(id);
        page.input.ime_seed(&page.page, &page.runtime)
    }

    /// Whole text and selection an on-screen keyboard sends after each
    /// of its edits: written into field that holds the caret, and its
    /// page is handed the change. Does nothing when no field holds it.
    pub fn ime_replace(&mut self, text: &str, start: usize, end: usize) {
        door!(self.ime_replace_body(text: &str, start: usize, end: usize))
    }

    fn ime_replace_body(&mut self, text: &str, start: usize, end: usize) {
        self.facts.last_input_secs = self.facts.now_secs;
        let Some((id, _)) = self.caret_holder() else { return };
        let page: &mut PageUi = self.stack.get_mut(id);
        let events: EventList = page.input.ime_replace(&mut page.page, &mut page.runtime, text, start, end);
        self.hand_events(id, &events);
    }

    /// Pages' own GPU work for one frame: each drawn page's
    /// `before_draw`, then the textures it handed its Surfaces go to
    /// the renderer. A window calls it after `frame` and before renderer
    /// prepares the pages.
    ///
    /// A page that is not drawn (under a fullscreen page, or cached) is
    /// not called: its GPU work would be for a picture nobody sees.
    ///
    /// Before that it uploads the pictures the drawn pages name. One
    /// marked `loading=lazy` goes to a decode thread and shows in a
    /// later frame (`is_loading_pictures`).
    #[cfg(feature = "gpu")]
    pub fn gpu_draw(&mut self, renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu) {
        self.gpu_draw_as(renderer, gpu, crate::pictures::LazyPictures::OnThread, None);
    }

    /// Makes the draw calls of one `Surface draw=gpu` of a page of this
    /// program: finds the page `place` is of and calls its
    /// `draw_surface_gpu`. What a window hands `UiRenderer::render_with`:
    /// `renderer.render_with(&mut pass, &mut |place, target| program.draw_gpu_surface(place, target))`.
    ///
    /// Returns false when the Surface is of no page of this program (a
    /// host's own page): the host draws that one.
    #[cfg(feature = "gpu")]
    pub fn draw_gpu_surface(&self, place: &gogo_wgpu::SurfacePlace, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>) -> bool {
        door!(&self.draw_gpu_surface_body(place: &gogo_wgpu::SurfacePlace, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>) -> bool)
    }

    #[cfg(feature = "gpu")]
    fn draw_gpu_surface_body(&self, place: &gogo_wgpu::SurfacePlace, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>) -> bool {
        for id in &self.stack.order {
            let page_ui: &PageUi = self.stack.get(*id);
            if !place.is_of(&page_ui.page) {
                continue;
            }
            let (Some(object), Some(surface)) = (self.objects[id.index()].as_ref(), gogo_ui::GpuSurface::of(&page_ui.page, place.surface)) else { return false };
            call_project((), || object.draw_surface_gpu(&self.app, surface, target, place));
            return true;
        }
        false
    }

    /// Asks each page that shows a `Surface draw=gpu` in the frame `renderer`
    /// prepared whether what its code draws there changed
    /// (`ui::<file>::SurfaceChanges`), and tells `renderer`, which paints a Surface
    /// that stayed the same only where something over or under it changed. A
    /// window calls it after `UiRenderer::prepare_pages` and before the renderer
    /// draws anything.
    ///
    /// A page is not believed about a Surface the window's last frame did not
    /// show, and that one counts as changed: the page answers for what it drew
    /// since it was last asked, and a picture of the window may be older.
    ///
    /// Without the call each Surface counts as changed in every frame.
    #[cfg(feature = "gpu")]
    pub fn ask_surface_changes(&mut self, renderer: &mut gogo_wgpu::UiRenderer) {
        door!(self.ask_surface_changes_body(renderer: &mut gogo_wgpu::UiRenderer))
    }

    #[cfg(feature = "gpu")]
    fn ask_surface_changes_body(&mut self, renderer: &mut gogo_wgpu::UiRenderer) {
        renderer.ask_surface_contents(&mut |place| self.surface_content(place));
    }

    /// What the page whose Surface `place` is draws there in this frame.
    ///
    /// Returns `None` for a Surface of no page of this program.
    #[cfg(feature = "gpu")]
    fn surface_content(&mut self, place: &gogo_wgpu::SurfacePlace) -> Option<gogo_wgpu::ContentId> {
        let id: PageId = self.stack.order.iter().copied().find(|id| place.is_of(&self.stack.get(*id).page))?;
        let page_ui: &mut PageUi = self.stack.get_mut(id);
        let surface: gogo_ui::GpuSurface = gogo_ui::GpuSurface::of(&page_ui.page, place.surface)?;
        let object: &mut Box<dyn PageObject<A>> = self.objects[id.index()].as_mut()?;
        let has_changed: bool = call_project(false, || object.has_surface_changed(&self.app, surface));
        let frame: u64 = self.window.gpu_frames;
        let shown: &mut crate::pages::SurfaceContent = match page_ui.surface_contents.iter().position(|shown| shown.surface == surface) {
            Some(at) => &mut page_ui.surface_contents[at],
            None => {
                page_ui.surface_contents.push(crate::pages::SurfaceContent { surface, content: gogo_wgpu::ContentId::next(), asked_in_frame: frame });
                page_ui.surface_contents.last_mut()?
            }
        };
        if has_changed || shown.asked_in_frame + 1 < frame {
            shown.content = gogo_wgpu::ContentId::next();
        }
        shown.asked_in_frame = frame;
        Some(shown.content)
    }

    /// `gpu_draw` for a host that lays out pages of its own beside the
    /// program's (`turbodot::pages`), drawn by the same renderer.
    ///
    /// Needed because the program's picture loader is the one loader of
    /// that renderer: it uploads the pictures `host_pages` draw too, and
    /// does not free a `release=unused` picture a live page of the host
    /// names. With plain `gpu_draw` a host's page shows an empty place
    /// where its picture belongs.
    #[cfg(feature = "gpu")]
    pub fn gpu_draw_beside(&mut self, renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu, host_pages: &dyn crate::pages::HostPages) {
        self.gpu_draw_as(renderer, gpu, crate::pictures::LazyPictures::OnThread, Some(host_pages));
    }

    /// Says a page of the host's own was freed. Next GPU frame then
    /// frees the `release=unused` pictures no live page names, as it
    /// does after a page of the program was freed.
    pub fn host_freed_a_page(&mut self) {
        self.has_freed_a_page = true;
    }

    /// True while pictures marked `loading=lazy` are being decoded, or
    /// last frame left a decoded one it draws for the next frame, or
    /// showed a picture made of outlines stretched from another size
    /// (its size was changing), whose exact size the next frame makes.
    ///
    /// Needed by a loop that draws no frame while nothing moves: it
    /// keeps drawing until they show, or they show only at next touch.
    #[cfg(feature = "gpu")]
    pub fn is_loading_pictures(&self) -> bool {
        self.pictures.is_loading() || self.assets.text_pictures.is_loading_unwoken() || self.assets.text.borrow().has_stretched_outlines() || self.assets.images.groups.is_loading() || !self.group_asks.is_empty()
    }

    /// Marks every picture as not on the GPU: ones from files, ones
    /// pages made in code.
    ///
    /// Needed for a renderer that was made new: it has none of them, and
    /// page would show an empty place where each belongs.
    #[cfg(feature = "gpu")]
    pub(crate) fn forget_uploads(&mut self) {
        door!(self.forget_uploads_body())
    }

    #[cfg(feature = "gpu")]
    fn forget_uploads_body(&mut self) {
        self.assets.images.forget_uploads();
        self.pictures.forget_requests();
        self.assets.text_pictures.forget_uploads();
        for (_, page_ui) in self.stack.iter_mut() {
            for picture in page_ui.code_pictures.iter_mut() {
                picture.is_uploaded = false;
            }
            for picture in page_ui.picture_textures.iter_mut() {
                picture.is_new = true;
            }
            // A new renderer has no picture of the page for its strips.
            page_ui.strip_picture = None;
            page_ui.runtime.forget_page_strip_picture();
        }
    }

    /// `gpu_draw`, with what this frame does with a `loading=lazy`
    /// picture, and with a host's own pages when it has some.
    #[cfg(feature = "gpu")]
    pub(crate) fn gpu_draw_as(&mut self, renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu, lazy: crate::pictures::LazyPictures, host_pages: Option<&dyn crate::pages::HostPages>) {
        door!(self.gpu_draw_as_body(renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu, lazy: crate::pictures::LazyPictures, host_pages: Option<&dyn crate::pages::HostPages>))
    }

    #[cfg(feature = "gpu")]
    fn gpu_draw_as_body(&mut self, renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu, lazy: crate::pictures::LazyPictures, host_pages: Option<&dyn crate::pages::HostPages>) {
        self.window.gpu_frames += 1;
        if !self.group_asks.is_empty() {
            self.assets.images.carry_out_group_asks(&mut self.group_asks);
        }
        let is_group_unloaded: bool = self.assets.images.groups.take_release_due();
        if self.has_freed_a_page || is_group_unloaded {
            self.has_freed_a_page = false;
            let stack: &PageStack = &self.stack;
            self.pictures.release_unshown(&mut self.assets.images, renderer, &gpu.device, |live| {
                stack.mark_pictures(live);
                if let Some(host_pages) = host_pages {
                    host_pages.mark_pictures(live);
                }
            });
        }
        if !self.kept_off_screen.is_empty() {
            self.relayout_pages_off_screen();
        }
        self.pictures.request_load_groups(&mut self.assets.images);
        let stack: &PageStack = &self.stack;
        let kept_off_screen: &[KeptOffScreen] = &self.kept_off_screen;
        let objects: &[Option<Box<dyn PageObject<A>>>] = &self.objects;
        let parent_of: &[Option<(PageId, NodeId)>] = &self.parent_of;
        self.pictures.upload_for_draws(&mut self.assets.images, renderer, &gpu.device, &gpu.queue, lazy, |wanted| {
            for id in &stack.order {
                // A child page left to warming is in the order with its
                // parent page, and not drawn: its pictures come from the
                // decode thread (`warm_piece`), never decoded in a frame.
                if !is_left_to_warming(objects, stack, parent_of, *id) {
                    stack.wanted_images_of(*id, wanted);
                }
            }
            for kept in kept_off_screen {
                stack.wanted_images_of(kept.page, wanted);
            }
            if let Some(host_pages) = host_pages {
                host_pages.wanted_images(wanted);
            }
        });
        self.assets.images.tell_loaded_groups();
        // Pictures of texts: uploaded as they land, decoded again when
        // they show after their pixels went (`TextPictures::frame_gpu`).
        if self.assets.text_pictures.has_landed() {
            let mut drawn: Vec<ImageKey> = std::mem::take(&mut self.text_pictures_drawn);
            drawn.clear();
            for id in &self.stack.order {
                self.stack.text_pictures_of(*id, &mut drawn);
            }
            for kept in &self.kept_off_screen {
                self.stack.text_pictures_of(kept.page, &mut drawn);
            }
            let assets: &mut UiAssets = &mut self.assets;
            assets.text_pictures.frame_gpu(&mut assets.images, renderer, &gpu.device, &gpu.queue, &drawn);
            self.text_pictures_drawn = drawn;
        }
        for &key in &self.code_pictures_to_release {
            renderer.release_image(&gpu.device, key);
        }
        self.code_pictures_to_release.clear();
        // Pixels pages made in code since last GPU frame.
        let Program { stack, assets, .. } = self;
        for (_, page_ui) in stack.iter_mut() {
            // Before the uploads below: a picture set on a Surface right
            // after one was taken off it has the same key.
            if !page_ui.cleared_pictures.0.is_empty() || !page_ui.cleared_pictures.1.is_empty() {
                release_cleared_pictures(page_ui, renderer, &gpu.device);
            }
            for picture in page_ui.code_pictures.iter_mut() {
                let Some(key) = picture.key else { continue };
                if !picture.is_uploaded {
                    assets.images.upload_image(renderer, &gpu.device, &gpu.queue, key, &picture.rgba, WholeSizePx::new(picture.width, picture.height));
                    picture.is_uploaded = true;
                }
            }
        }
        for &key in &self.pictures_to_release {
            let external: gogo_wgpu::ExternalImage = renderer.external_image(key);
            renderer.release_external_image(&gpu.device, external);
        }
        self.pictures_to_release.clear();
        for i in 0..self.stack.order.len() {
            let id: PageId = self.stack.order[i];
            let Some(mut object) = self.objects[id.index()].take() else { continue };
            self.nav.caller = Some(id);
            {
                let (page_ui, others) = self.stack.one_and_others(id);
                page_ui.target_format = Some(renderer.target_format());
                page_ui.depth_format = renderer.depth_format();
                // No other page to call into: the pages are lent to
                // `page_gpu`, which draws them.
                let no_others: OtherLivePages<'_, A> = OtherLivePages { objects: &mut [], before: &mut [], after: &mut [], split_at: id.index(), own: id, parent_of: &self.parent_of, is_asleep: &self.is_asleep, is_passed: &self.is_passed, back_stack: &self.window.back_stack, signals_to_hear: &mut self.signals_to_hear, backdrop: None, backdrop_hearer: None };
                let languages: &mut Languages = &mut self.languages;
                let mut host: Host<'_, A> = Host { app: &mut self.app, ui: page_ui, nav: &mut self.nav, fonts: Fonts { text: &self.assets.text, scripts: &mut languages.script_fonts }, platform: Platform { asks: &mut self.platform_asks, caller: id }, sound: Sound { asks: &mut self.sound_asks }, files: Files { asks: &mut self.files_asks, caller: id }, updates: Updates { state: &mut self.updates }, assets: Assets { images: &self.assets.images, asks: &mut self.group_asks, asker: Some(id) }, device: DeviceRef { facts: &self.facts, page: id }, language: Language { pick: &mut languages.pick }, others: no_others };
                let mut page_gpu: PageGpu<'_> = PageGpu { device: &gpu.device, queue: &gpu.queue, renderer: &mut *renderer, assets: &self.assets, others, kept: &self.kept_off_screen };
                call_project((), || object.before_draw(&mut host, &mut page_gpu));
            }
            self.nav.caller = None;
            self.objects[id.index()] = Some(object);
            // Textures the page handed its Surfaces, to the renderer.
            let page_ui: &mut PageUi = self.stack.get_mut(id);
            for k in 0..page_ui.picture_textures.len() {
                let pixels: gogo_wgpu::Pixels = std::mem::replace(&mut page_ui.picture_textures[k].pixels, gogo_wgpu::Pixels::Same);
                if !std::mem::replace(&mut page_ui.picture_textures[k].is_new, false) {
                    if let (gogo_wgpu::Pixels::Changed, Some(key)) = (pixels, page_ui.picture_textures[k].key) {
                        let external: gogo_wgpu::ExternalImage = renderer.external_image(key);
                        renderer.set_external_image(&gpu.device, external, gogo_wgpu::Tex_Image_Straight_Srgb_4xU8_RGBA::new(&page_ui.picture_textures[k].texture), pixels);
                    }
                    continue;
                }
                let node: NodeId = page_ui.picture_textures[k].node;
                let key: ImageKey = match page_ui.picture_textures[k].key {
                    Some(key) => key,
                    None => {
                        // Named by page and node: next page in this place
                        // takes the key over, so none is made per open.
                        let key: ImageKey = self.assets.images.intern(&format!("turbodot://page/{}/texture/{}", id.index(), node.index()));
                        page_ui.picture_textures[k].key = Some(key);
                        key
                    }
                };
                // Written at every new texture: the Surface may have
                // shown pixels in between (`set_picture`).
                page_ui.runtime.set_prop(node, prop::SOURCE, key);
                // The texture's size, for a Surface that takes its
                // picture's shape (`aspect=natural`): laid out again
                // below, in this frame.
                let size: WholeSizePx = WholeSizePx::new(page_ui.picture_textures[k].texture.width(), page_ui.picture_textures[k].texture.height());
                if self.assets.images.set_size(key, size) {
                    page_ui.runtime.dirty = true;
                }
                let external: gogo_wgpu::ExternalImage = renderer.external_image(key);
                renderer.set_external_image(&gpu.device, external, gogo_wgpu::Tex_Image_Straight_Srgb_4xU8_RGBA::new(&page_ui.picture_textures[k].texture), pixels);
            }
            // What page wrote in `before_draw` shows in the frame being
            // drawn. Needed because a Surface names its first texture
            // here, after the pages were laid out: without this the user
            // sees an empty place for one frame.
            if page_ui.runtime.dirty && self.window.size != SizeEpx::ZERO {
                let size_px: WholeSizePx = (self.window.size * self.window.px_per_epx).to_whole().at_least_one();
                page_ui.relayout(size_px, self.window.px_per_epx, &self.assets);
            }
            // A slot shows the page as strips of its picture
            // (`each page_strip`): the picture, drawn once, of the page
            // as it is at rest. Made here, before the frame is drawn, so
            // no frame shows the page whole in between.
            let wants_picture: bool = page_ui.runtime.page_strips_want_picture() && page_ui.kept.is_laid_out() && self.window.size != SizeEpx::ZERO;
            if wants_picture {
                let px_per_epx: PxPerEpx = page_ui.laid_out_px_per_epx();
                let place: RectEpx = page_ui.viewport.unwrap_or(RectEpx { x: gogo_ui::Epx::ZERO, y: gogo_ui::Epx::ZERO, w: self.window.size.w, h: self.window.size.h });
                let picture_px: WholeSizePx = (SizeEpx { w: place.w, h: place.h } * px_per_epx).to_whole().at_least_one();
                // Named by page: the next page in this place takes the
                // key over.
                let key: ImageKey = self.assets.images.intern(&format!("turbodot://page/{}/strips", id.index()));
                let tile: gogo_wgpu::Tex_Tile_Premul_Srgb_4xU8_RGBA = {
                    // The page's own list with those of the pages in
                    // its boxes, as a frame hands them to the renderer:
                    // a child page is in the picture, after the box it
                    // is in.
                    let mut lists: Vec<(Vec<Draw>, &gogo_ui::Page)> = Vec::new();
                    self.list_page_and_children(id, true, None, &mut |draws, page| lists.push((draws.to_vec(), page)));
                    let lists: Vec<(&[Draw], &gogo_ui::Page)> = lists.iter().map(|(draws, page)| (draws.as_slice(), *page)).collect();
                    let mut text = self.assets.text.borrow_mut();
                    // A `draw=gpu` Surface of these pages is in the
                    // picture as its code draws it now, once: the code
                    // is asked here, as a frame asks it.
                    renderer.render_pages_to_texture(&gpu.device, &gpu.queue, lists.as_slice(), &mut text, self.assets.locale.as_deref(), px_per_epx, gogo_ui::PointEpx { x: place.x, y: place.y }, picture_px, Some(&mut |place, target| {
                        self.draw_gpu_surface_body(place, target);
                    }))
                };
                let external: gogo_wgpu::ExternalImage = renderer.external_image(key);
                // As a tile: its colors are multiplied by alpha, and
                // the strips are drawn so.
                renderer.set_external_tile(&gpu.device, external, &tile, gogo_wgpu::Pixels::Changed);
                self.assets.images.set_size(key, picture_px);
                let page_ui: &mut PageUi = self.stack.get_mut(id);
                page_ui.strip_picture = Some(key);
                page_ui.runtime.set_page_strip_picture(key, picture_px);
                let size_px: WholeSizePx = (self.window.size * self.window.px_per_epx).to_whole().at_least_one();
                page_ui.relayout(size_px, self.window.px_per_epx, &self.assets);
            } else if let Some(key) = page_ui.strip_picture.filter(|_| !page_ui.runtime.has_page_strips()) {
                let external: gogo_wgpu::ExternalImage = renderer.external_image(key);
                renderer.release_external_image(&gpu.device, external);
                page_ui.strip_picture = None;
            }
        }
        self.carry_out_requests();
    }

    /// One piece of warming the pages marked `Page::HINT_PRELOAD`
    /// that are alive, laid out and not drawn: texts of a page's draw
    /// list are shaped and their letters drawn for `WARM_PIECE_TIME`
    /// (`UiRenderer::warm_text`), and the pictures the list names are
    /// decoded on the decode thread (`PictureLoader::request_ahead`).
    /// A piece uploads decoded pictures for `WARM_PIECE_TIME` too, one
    /// at least (`PictureLoader::upload_decoded`): ones of these pages,
    /// and ones a frame left because it did not draw them. What a piece
    /// wrote goes to the GPU at its end.
    ///
    /// Needed so such a page's first drawn frame shapes no text, draws
    /// no letter and decodes no picture. A loop that waits for the user
    /// calls it between waits, before `idle_work`, and stops at an
    /// input; a host with a loop of its own does the same.
    ///
    /// A page laid out again (its language, the screen, a write of its
    /// code) is warmed again: what is kept costs a lookup. A page that
    /// is opened before it is warm pays what is left in its frame.
    /// A page whose texts found the letters' texture full
    /// (`Warmed::Full`) is left as it is until its next layout.
    ///
    /// WARNING: call it between frames, never between `gpu_draw` and
    /// the pass that draws the frame.
    ///
    /// Returns true while more is left: call again.
    #[cfg(feature = "gpu")]
    pub fn warm_piece(&mut self, renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu) -> bool {
        door!(self.warm_piece_body(renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu) -> bool)
    }

    #[cfg(feature = "gpu")]
    fn warm_piece_body(&mut self, renderer: &mut gogo_wgpu::UiRenderer, gpu: &crate::gpu::Gpu) -> bool {
        let until: std::time::Instant = std::time::Instant::now() + WARM_PIECE_TIME;
        let Program { objects, stack, parent_of, kept_off_screen, warming, pictures, assets, window, .. } = self;
        let px_per_epx: &PxPerEpx = &window.px_per_epx;
        let mut is_more_left: bool = false;
        let mut has_shaped: bool = false;
        let mut has_written: bool = pictures.upload_decoded(&mut assets.images, renderer, &gpu.device, &gpu.queue, until) != 0;
        assets.images.tell_loaded_groups();
        for index in 0..objects.len() {
            if !objects[index].as_ref().is_some_and(|object| object.hints_preload()) {
                continue;
            }
            let id: PageId = PageId::from_index(index);
            if !stack.contains(id) || kept_off_screen.iter().any(|kept| kept.page == id) {
                continue;
            }
            let page: &PageUi = stack.get(id);
            let has_room: bool = page.viewport.is_none_or(|rect| rect.w > Epx(0.0) && rect.h > Epx(0.0));
            if !page.kept.is_laid_out() || !has_room || is_page_drawn(stack, parent_of, id) {
                continue;
            }
            if warming.len() <= index {
                warming.resize(index + 1, PageWarming::default());
            }
            let state: &mut PageWarming = &mut warming[index];
            if state.layout != page.layouts {
                *state = PageWarming { layout: page.layouts, ..PageWarming::default() };
            }
            if state.is_text_shaped && state.are_pictures_loaded {
                continue;
            }
            state.pieces += 1;
            if !state.are_pictures_loaded {
                let is_one_to_come: bool = pictures.request_ahead(&assets.images, |wanted| stack.wanted_images_of(id, wanted));
                state.are_pictures_loaded = !is_one_to_come;
                is_more_left |= is_one_to_come;
            }
            if !state.is_text_shaped && has_shaped {
                // One page's texts a piece: this page's come next.
                is_more_left = true;
                continue;
            }
            if !state.is_text_shaped {
                has_shaped = true;
                has_written = true;
                let text: &mut TextEngine = &mut assets.text.borrow_mut();
                let locale: Option<&Locale> = assets.locale.as_deref();
                // Page's own list, then the list of its node drawn above
                // its child pages: `text_next` counts through both.
                let own: usize = page.draws.len();
                let (list, from): (&[Draw], usize) = if state.text_next < own { (&page.draws, state.text_next) } else { (&page.top_draws, state.text_next - own) };
                let base: usize = if state.text_next < own { 0 } else { own };
                match renderer.warm_text(&gpu.device, &gpu.queue, list, &page.page, from, *px_per_epx, text, locale, until) {
                    gogo_wgpu::Warmed::All if base == 0 && !page.top_draws.is_empty() => state.text_next = own,
                    gogo_wgpu::Warmed::All | gogo_wgpu::Warmed::Full => state.is_text_shaped = true,
                    gogo_wgpu::Warmed::UpTo(next) => state.text_next = base + next,
                }
                is_more_left |= !state.is_text_shaped;
            }
            if state.is_text_shaped && state.are_pictures_loaded {
                // Once a layout of a marked page: where a slow first
                // open is looked for, this line says the page was warm.
                let root: &gogo_ui::page::Node = &page.page.nodes[NodeId::new(0)];
                let name: &str = if root.name == gogo_ui::NO_STR { "a page" } else { page.page.str(root.name) };
                log::info!("TURBODOT_WARM {name} is warm after {} pieces", state.pieces);
            }
        }
        if has_written {
            // No frame is drawn while the user rests: without this the
            // letters and pictures written above would reach the GPU in
            // the frame of the user's next touch.
            gpu.queue.submit(std::iter::empty());
        }
        // Decoded pictures no page here waits for (a frame left them,
        // their page is drawn by now): next piece uploads more.
        is_more_left || pictures.has_decoded()
    }

    /// Program's clock, in seconds: sum of every frame's `dt`, unless
    /// host sets it (`set_now_secs`). State reads it as
    /// `DeviceRef::now_secs`.
    pub fn now_secs(&self) -> f64 {
        self.facts.now_secs
    }

    /// Sets program's clock. From first call on, `frame` leaves the
    /// clock alone: host calls again before each frame and each input.
    ///
    /// Needed by a host with a real clock: the loop sets seconds since
    /// its start, so a timer of program's state runs on while no frame
    /// is drawn.
    pub fn set_now_secs(&mut self, now_secs: f64) {
        self.is_clock_from_host = true;
        self.facts.now_secs = now_secs;
    }

    /// Clock (`now_secs`) at program's last input: a touch sample, a
    /// key, a wheel turn, back, text of the keyboard. 0 before first
    /// input.
    pub fn last_input_secs(&self) -> f64 {
        self.facts.last_input_secs
    }

    /// How long user has rested, in seconds: time since last input, and
    /// 0 while a finger is on the screen or a mouse button is held
    /// (`DeviceRef::rest_secs`, what a page and state read).
    pub fn rest_secs(&self) -> f64 {
        self.facts.rest_secs()
    }

    /// Counts an input host kept for itself as program's last input: a
    /// key pressed while no control of program's has the keyboard.
    ///
    /// Needed so `last_input_secs` holds for every input of user's:
    /// state that waits for user to rest waits after such a key too.
    /// Every input handed to program counts itself.
    pub fn note_input(&mut self) {
        self.facts.last_input_secs = self.facts.now_secs;
    }

    /// True while pages follow their files (`follow_page_files`).
    ///
    /// Needed by a loop that sleeps until user acts: it then wakes now
    /// and again to look for a save.
    #[cfg(feature = "window")]
    pub(crate) fn follows_page_files(&self) -> bool {
        self.reload.is_on()
    }

    /// True when a page's file was saved since last frame.
    #[cfg(feature = "window")]
    pub(crate) fn has_saved_page_file(&self) -> bool {
        self.reload.has_pending_change()
    }

    /// Tells program's state that the GPU pages are drawn with is there
    /// (`App::gpu_ready`). Host calls it once, before first frame and
    /// before `restore_pages`.
    #[cfg(feature = "gpu")]
    pub fn gpu_ready(&mut self, gpu: &crate::gpu::Gpu) {
        door!(self.gpu_ready_body(gpu: &crate::gpu::Gpu))
    }

    #[cfg(feature = "gpu")]
    fn gpu_ready_body(&mut self, gpu: &crate::gpu::Gpu) {
        self.call_app(|host| A::gpu_ready(host, gpu));
        self.carry_out_requests();
    }

    /// Tells program's state, then every live page, that the screen
    /// changed (`App::screen_changed`, `Page::screen_changed`). Host
    /// calls it once screen's new facts are set (`set_px_per_epx`,
    /// `set_screen_and_insets`), before `frame`.
    pub fn screen_changed(&mut self) {
        door!(self.screen_changed_body())
    }

    fn screen_changed_body(&mut self) {
        self.tell_app_and_pages(A::screen_changed, |page, host| page.screen_changed(host));
    }

    /// Tells every live page, then program's state, that program goes
    /// to background (`Page::paused`, `App::paused`).
    ///
    /// Needed in that order because state saves in this call: each
    /// page first ends what a finger is doing on it, so the save holds
    /// it.
    pub fn paused(&mut self) {
        door!(self.paused_body())
    }

    fn paused_body(&mut self) {
        self.tell_pages_and_app(|page, host| page.paused(host), A::paused);
    }

    /// Tells program's state, then every live page, that program is in
    /// front again (`App::resumed`, `Page::resumed`).
    pub fn resumed(&mut self) {
        door!(self.resumed_body())
    }

    fn resumed_body(&mut self) {
        // Before the pages hear of it: the person may come back from the
        // OS's settings.
        self.follow_os_motion();
        self.tell_app_and_pages(A::resumed, |page, host| page.resumed(host));
    }

    /// Tells every live page, then program's state, that window is
    /// closing (`Page::quitting`, `App::quitting`): pages first, as at
    /// `paused`, so state's last save holds what each page ended.
    pub fn quitting(&mut self) {
        door!(self.quitting_body())
    }

    fn quitting_body(&mut self) {
        self.tell_pages_and_app(|page, host| page.quitting(host), A::quitting);
    }

    /// Asks the live pages, also one that is not drawn, whether the window
    /// may close (`Page::may_close`), until one says no. Asked before
    /// `quitting`.
    ///
    /// Returns false when one said no: it shows its question now.
    pub fn may_close(&mut self) -> bool {
        door!(self.may_close_body() -> bool)
    }

    fn may_close_body(&mut self) -> bool {
        // Its pages can't be asked, and the window must close all the same.
        #[cfg(feature = "live")]
        if crate::live::is_code_stopped() {
            return true;
        }
        let pages: Vec<PageId> = (0..self.objects.len()).map(PageId::from_index).filter(|id| self.objects[id.index()].is_some() && self.stack.contains(*id)).collect();
        let may_close: bool = pages.into_iter().all(|id| self.call(id, |page, host| page.may_close(host)));
        self.carry_out_requests();
        may_close
    }

    /// Tells every live page, then program's state, that window lost
    /// keyboard's focus (`Page::focus_lost`, `App::focus_lost`): pages
    /// first, as at `paused`, a PC's nearest call to it, so a save
    /// state makes here holds what each page ended. A captured mouse
    /// is freed by `set_window_focused`.
    pub fn focus_lost(&mut self) {
        door!(self.focus_lost_body())
    }

    fn focus_lost_body(&mut self) {
        self.tell_pages_and_app(|page, host| page.focus_lost(host), A::focus_lost);
    }

    /// Tells program's state, then every live page, that OS says memory
    /// is short (`App::memory_low`, `Page::memory_low`), then frees
    /// every cached page (`free_cached_pages`) and every page a box
    /// keeps asleep (`free_pages_asleep`).
    pub fn memory_low(&mut self) {
        door!(self.memory_low_body())
    }

    fn memory_low_body(&mut self) {
        self.tell_app_and_pages(A::memory_low, |page, host| page.memory_low(host));
        self.free_cached_pages();
        self.free_pages_asleep();
        self.carry_out_requests();
    }

    /// Hands program's state a photo another app shared into this one
    /// (`App::image_shared_in`).
    pub fn image_shared_in(&mut self, image: SharedImage) {
        door!(self.image_shared_in_body(image: SharedImage))
    }

    fn image_shared_in_body(&mut self, image: SharedImage) {
        self.call_app(|host| A::image_shared_in(host, image));
        self.carry_out_requests();
    }

    /// One piece of state's idle work (`App::idle_work`).
    ///
    /// Returns true while more is left.
    pub fn idle_work(&mut self) -> bool {
        door!(self.idle_work_body() -> bool)
    }

    fn idle_work_body(&mut self) -> bool {
        let is_more_left: bool = self.call_app(A::idle_work);
        self.carry_out_requests();
        is_more_left
    }

    /// Calls `tell_app` with program's state, then `tell_page` with
    /// every live page, also one that is not drawn; then does what they
    /// asked of `Nav`.
    fn tell_app_and_pages(&mut self, tell_app: fn(&mut AppHost<'_, A>), tell_page: fn(&mut dyn PageObject<A>, &mut Host<'_, A>)) {
        self.call_app(tell_app);
        self.tell_live_pages(tell_page);
        self.carry_out_requests();
    }

    /// Calls `tell_page` with every live page, also one that is not
    /// drawn, then `tell_app` with program's state; then does what they
    /// asked of `Nav`.
    ///
    /// Needed for calls that say user left program (`paused`,
    /// `quitting`, `focus_lost`): state hears last, so it saves what
    /// pages just ended.
    fn tell_pages_and_app(&mut self, tell_page: fn(&mut dyn PageObject<A>, &mut Host<'_, A>), tell_app: fn(&mut AppHost<'_, A>)) {
        self.tell_live_pages(tell_page);
        self.call_app(tell_app);
        self.carry_out_requests();
    }

    /// Calls `tell_page` with every live page, also one that is not
    /// drawn.
    fn tell_live_pages(&mut self, tell_page: fn(&mut dyn PageObject<A>, &mut Host<'_, A>)) {
        for index in 0..self.objects.len() {
            let id: PageId = PageId::from_index(index);
            if self.objects[index].is_none() || !self.stack.contains(id) {
                continue;
            }
            self.call(id, tell_page);
        }
    }

    /// Calls a function of program's state (`App`) with what it gets.
    /// No page's function is running: every live page is in reach
    /// (`AppHost::with_page`).
    #[inline]
    fn call_app<R>(&mut self, f: impl FnOnce(&mut AppHost<'_, A>) -> R) -> R {
        let slots: &mut [Option<PageUi>] = self.stack.slots_mut();
        let split_at: usize = slots.len();
        let others: OtherLivePages<'_, A> = OtherLivePages { objects: &mut self.objects, before: slots, after: &mut [], split_at, own: PageId::NONE, parent_of: &self.parent_of, is_asleep: &self.is_asleep, is_passed: &self.is_passed, back_stack: &self.window.back_stack, signals_to_hear: &mut self.signals_to_hear, backdrop: self.window.backdrop, backdrop_hearer: self.window.backdrop_hearer };
        let languages: &mut Languages = &mut self.languages;
        let mut host: AppHost<'_, A> = AppHost {
            app: &mut self.app,
            nav: &mut self.nav,
            fonts: Fonts { text: &self.assets.text, scripts: &mut languages.script_fonts },
            platform: AppPlatform { asks: &mut self.platform_asks },
            sound: Sound { asks: &mut self.sound_asks },
            files: &mut self.files_asks,
            updates: Updates { state: &mut self.updates },
            assets: Assets { images: &self.assets.images, asks: &mut self.group_asks, asker: None },
            device: DeviceRef { facts: &self.facts, page: PageId::NONE },
            language: Language { pick: &mut languages.pick },
            others,
        };
        f(&mut host)
    }

    /// Back request: Android back key, Esc on PC, a swipe. Page on screen
    /// answers first (`Page::back`). If it leaves, page before it shows.
    ///
    /// Returns false when first page was asked to leave: nothing is before
    /// it. Phone then puts program in background, PC does nothing.
    pub fn back(&mut self) -> bool {
        door!(self.back_body() -> bool)
    }

    fn back_body(&mut self) -> bool {
        self.facts.last_input_secs = self.facts.now_secs;
        // The back key, Esc or a swipe: no press to start from.
        self.window.pressed_at = None;
        // A tab or a bar the mouse drags goes back to its place, and the
        // page stays.
        if self.cancel_pane_drag() || self.stack.cancel_drag() || self.close_menu() {
            return true;
        }
        // A child page that has the keyboard, and the pages that hold it,
        // are asked before a selection is dropped: a find bar that
        // selected what it found closes at the first Esc.
        let top: PageId = self.top();
        if self.back_to_focused(top) {
            self.carry_out_requests();
            return true;
        }
        // A Document's selection goes first, as on a phone: the back key
        // drops it, and the page stays.
        if self.stack.drop_selection() {
            return true;
        }
        let was_used: bool = self.back_once(None);
        self.carry_out_requests();
        was_used
    }

    /// Back on the first page of a window that is not the program's first:
    /// the window closes. The first window's first page leaves back to the
    /// host.
    ///
    /// Returns true when it asked for the close.
    #[cold]
    #[inline(never)]
    fn close_window_on_back(&mut self) -> bool {
        let in_turn: WindowId = self.facts.window_in_turn;
        if in_turn == WindowId::FIRST {
            return false;
        }
        self.ask_to_close_window(in_turn);
        true
    }

    /// Page on screen: last one of back stack.
    pub(crate) fn top(&self) -> PageId {
        *self.window.back_stack.last().expect("a program has a first page")
    }

    /// Calls a function of page `id` with what a page gets. `R`'s default is
    /// the answer of a page whose code can't be called (`call_project`).
    fn call<R: Default>(&mut self, id: PageId, f: impl FnOnce(&mut dyn PageObject<A>, &mut Host<'_, A>) -> R) -> R {
        let mut object: Box<dyn PageObject<A>> = self.objects[id.index()].take().expect("a live page has its struct");
        self.nav.caller = Some(id);
        let (ui, before, after) = self.stack.one_and_other_slots(id);
        let others: OtherLivePages<'_, A> = OtherLivePages { objects: &mut self.objects, before, after, split_at: id.index(), own: id, parent_of: &self.parent_of, is_asleep: &self.is_asleep, is_passed: &self.is_passed, back_stack: &self.window.back_stack, signals_to_hear: &mut self.signals_to_hear, backdrop: self.window.backdrop, backdrop_hearer: self.window.backdrop_hearer };
        let languages: &mut Languages = &mut self.languages;
        let mut host: Host<'_, A> = Host { app: &mut self.app, ui, nav: &mut self.nav, fonts: Fonts { text: &self.assets.text, scripts: &mut languages.script_fonts }, platform: Platform { asks: &mut self.platform_asks, caller: id }, sound: Sound { asks: &mut self.sound_asks }, files: Files { asks: &mut self.files_asks, caller: id }, updates: Updates { state: &mut self.updates }, assets: Assets { images: &self.assets.images, asks: &mut self.group_asks, asker: Some(id) }, device: DeviceRef { facts: &self.facts, page: id }, language: Language { pick: &mut languages.pick }, others };
        let result: R = call_project(R::default(), || f(object.as_mut(), &mut host));
        self.nav.caller = None;
        self.objects[id.index()] = Some(object);
        result
    }

    /// Hands each page the `autorepeat` events its Buttons held down
    /// counted in this frame's `Input::tick`, in the order they fell due.
    ///
    /// Returns true when a page was told: what its code wrote needs a
    /// layout.
    fn tell_autorepeats(&mut self) -> bool {
        let mut did_tell: bool = false;
        let mut from: usize = 0;
        while let Some((id, events)) = self.stack.next_autorepeats(from) {
            self.hand_events(id, &events);
            did_tell = true;
            from = id.index() + 1;
        }
        did_tell
    }

    /// Hands each page the `on:select` events of its Documents whose
    /// selection this frame's layout changed.
    ///
    /// Returns true when a page heard one: its code may have written into
    /// a page.
    fn tell_document_events(&mut self) -> bool {
        let mut did_tell: bool = false;
        let mut from: usize = 0;
        while let Some((id, events)) = self.stack.next_document_events(from) {
            self.hand_events(id, &events);
            did_tell = true;
            from = id.index() + 1;
        }
        did_tell
    }

    /// Hands each page the flips of its arrangements that have landed
    /// since it was last asked, as events of its
    /// `on:arrangement_settled=` lines.
    ///
    /// Needed once a frame, after pages are laid out: only then is it
    /// known whether a flip asked in this frame moves anything.
    ///
    /// Returns true when a page heard one: its code may have written
    /// into a page.
    fn tell_settled_arrangements(&mut self) -> bool {
        let mut did_tell: bool = false;
        let mut from: usize = 0;
        while let Some((id, events)) = self.stack.next_settled_arrangements(from) {
            self.hand_events(id, &events);
            did_tell = true;
            from = id.index() + 1;
        }
        did_tell
    }

    /// Hands a page its events, then does what page asked for.
    pub(crate) fn hand_events(&mut self, id: PageId, events: &[Event]) {
        for event in events {
            self.call(id, |page, host| page.handle(host, event));
        }
        self.carry_out_requests();
    }

    /// Does `request`, as if a page had asked for it, and all it leads to.
    fn carry_out(&mut self, request: Request<A>) {
        // The request's type is the project's own: `door!` can't name it.
        #[cfg(feature = "live")]
        crate::live::carry_out(self, request);
        #[cfg(not(feature = "live"))]
        self.carry_out_body(request);
    }

    pub(crate) fn carry_out_body(&mut self, request: Request<A>) {
        self.carry_out_one(request);
        self.carry_out_requests();
    }

    /// Does what pages asked of `Nav`, in order asked. A page called on the
    /// way may ask for more. Then tells page on screen that it arrived,
    /// when it did; what that page asks in turn is carried out too.
    fn carry_out_requests(&mut self) {
        door!(self.carry_out_requests_body())
    }

    fn carry_out_requests_body(&mut self) {
        loop {
            self.carry_out_asked();
            if !self.tell_arrival() {
                return;
            }
        }
    }

    /// Carries out what pages asked of load groups (`Host::assets`), then
    /// tells each page that waits for a group that it is loaded
    /// (`Page::group_loaded`). A page that is gone is skipped.
    ///
    /// Needed at a frame's start, before pages' `frame`: a page that
    /// waits behind a loading screen opens the next page in the frame
    /// after the group's last upload.
    #[cold]
    #[inline(never)]
    fn tell_load_groups(&mut self) {
        self.assets.images.carry_out_group_asks(&mut self.group_asks);
        for (id, group) in self.assets.images.groups.take_to_tell() {
            if self.objects.get(id.index()).is_none_or(|object| object.is_none()) {
                continue;
            }
            self.call(id, |page, host| page.group_loaded(host, group));
        }
    }

    /// Calls `arrived` of page on screen (and of its child pages),
    /// once per arrival: no page is on its way, and that page has not
    /// had the call since it came on top. A page opened in a box, or shown
    /// there again, gets it alone.
    ///
    /// Inlined by force: every frame asks, and nearly none has an arrival
    /// to tell. With plain `#[inline]` compiler kept it and
    /// `carry_out_asked` out of line: 5 instructions more a still frame
    /// (GitHub's perf job at Storvald `a9095d8`).
    ///
    /// Returns true when it made the call.
    #[inline(always)]
    fn tell_arrival(&mut self) -> bool {
        let top: PageId = self.top();
        if self.is_page_arriving_or_leaving() {
            return false;
        }
        if let Some(opened) = self.take_page_to_arrive() {
            self.call_with_children(opened, |page, host| page.arrived(host));
            return true;
        }
        if self.window.arrived == Some(top) {
            return false;
        }
        self.window.arrived = Some(top);
        self.call_with_children(top, |page, host| page.arrived(host));
        true
    }

    /// Debug build: stops the program when the page that just asked the
    /// device for a photo could not hear the answer after the OS ended
    /// the program: a program that lists pages that come back
    /// (`restorable`), and an asking page that is not among them, nor the
    /// first page.
    ///
    /// Needed because that answer comes in a fresh program, rarely, and
    /// is lost there with nothing to say so.
    fn check_asking_page(&mut self) {
        self.platform_asks.is_unchecked = false;
        #[cfg(debug_assertions)]
        for (waiting, asked) in [(self.platform_asks.waiting_photo, "asked for a photo"), (self.platform_asks.waiting_save, "asked to save a picture")] {
            if let Some(id) = waiting
                && !self.restorers.is_empty()
                && self.window.back_stack.first() != Some(&id)
                && let Some(object) = self.objects[id.index()].as_ref()
            {
                let page_type: TypeId = object.page_type();
                let is_on_stack: bool = self.window.back_stack.contains(&id);
                let is_listed: bool = self.restorers.iter().any(|restorer| restorer.page_type == page_type);
                assert!(is_on_stack && is_listed, "page `{}` {asked}, and would not hear the answer after the OS ends the program meanwhile: {}", object.page_type_name(), if is_on_stack { "list it among the pages that come back (`Program::restorable`)" } else { "only a page of the back stack comes back; ask from it" });
            }
        }
    }

    /// Carries out a page's ask for another language (`Language::set`).
    ///
    /// Needed out of line, never folded into `carry_out_asked`: that
    /// runs every frame and after every call into a page, and nearly
    /// none of them asked for a language.
    #[cold]
    #[inline(never)]
    fn switch_to_asked_language(&mut self) {
        if let Some(tag) = self.languages.pick.ask.take() {
            self.languages.pick.picked = tag;
            self.follow_language();
        }
    }

    /// Does what pages asked of `Nav` since the last call, in the order
    /// asked, and has each page hear the signals raised for it.
    ///
    /// Inlined by force, as `tell_arrival`: every frame asks, and nearly
    /// none has anything to carry out.
    #[inline(always)]
    fn carry_out_asked(&mut self) {
        if self.platform_asks.is_unchecked {
            self.check_asking_page();
        }
        self.nav.did_page_call_another = false;
        while !self.nav.requests.is_empty() || self.nav.has_signals_to_hear || self.languages.pick.ask.is_some() {
            // Language first: a page opened in the same call is made in
            // the new one.
            if self.languages.pick.ask.is_some() {
                self.switch_to_asked_language();
            }
            if self.nav.has_signals_to_hear {
                self.hand_signals_to_hear();
            }
            for request in std::mem::take(&mut self.nav.requests) {
                self.carry_out_one(request);
            }
        }
    }

    fn carry_out_one(&mut self, request: Request<A>) {
        // In the window of the page that asked, which may not have the turn.
        let turn_before: Option<WindowId> = self.turn_to_asker(request.asker());
        match request {
            Request::Go { page, asker } => {
                self.note_go_from_stand_in(asker);
                match self.box_for_pages_of(asker).filter(|_| !page.is_overlay()) {
                    Some((parent, node)) => self.open_inside(parent, node, page),
                    None => self.open_over_top(page, Arrival::Plays),
                }
                self.forget_stand_in_due();
            }
            Request::Replace { page, asker } => match self.box_for_pages_of(asker) {
                Some((parent, node)) => self.replace_inside(parent, node, page),
                None => self.replace(page),
            },
            Request::OpenInside { parent, node, page } => self.open_inside(parent, node, page),
            Request::BackToFirst { parent, node } => self.back_to_first(parent, node),
            Request::ReplayPageTransition { asker, node, direction } => self.replay_page_transition(asker, node, direction),
            Request::Back { asker } => {
                self.back_once(asker);
            }
            Request::Preload(page) => self.preload(page),
            Request::Layer { page, .. } => self.add_layer_object(page),
            Request::Backdrop { page, .. } => self.set_backdrop_object(page),
            #[cfg(feature = "ads")]
            Request::AdsEnabled(is_enabled) => self.set_ads_enabled(is_enabled),
            Request::ThemeVariant(variant) => self.set_theme_variant(&variant),
            Request::Accent(color) => self.set_accent(color),
            Request::MotionSettings(settings) => self.set_motion_settings(settings),
            Request::DebugPainting(painting) => self.set_debug_painting(painting),
            Request::PageTransitionTuning(tuning) => self.set_page_transition_tuning(tuning),
            Request::SetChildPage { parent, node, page } => self.set_child_page(parent, node, page),
            Request::RemoveChildPage { parent, node } => self.remove_child_page(parent, node),
            Request::ShowChildPage { parent, node, key, make } => self.show_child_page(parent, node, key, make),
            Request::CloseChildPage { parent, node, key } => self.close_child_page(parent, node, key),
            Request::MoveChildPageHere { parent, node, from, key, as_key } => self.move_child_page_here(parent, node, from, key, as_key),
            Request::KeepOffScreen { keeper, handle, page, size } => self.keep_off_screen(keeper, handle, page, size),
            Request::ShowWindow { asker, name, options, make } => self.show_window(asker, name, options, make),
            Request::CloseWindow { name } => self.ask_to_close_window_named(&name),
            Request::MoveWindowWithPointer { name } => self.ask_window_to_follow_pointer(&name),
            Request::BringPaneWindowToFront { page, pane } => self.bring_pane_window_to_front(page, pane),
        }
        if let Some(before) = turn_before {
            self.turn_to(before);
        }
    }

    /// Hands each page the signals other pages raised for it since it was
    /// last asked (`Host::emit`): its child pages', and the backdrop
    /// page's while it is on top of the backdrop, as the handlers its
    /// file wires them to.
    ///
    /// Needed here, among what pages asked of `Nav`: a page hears another
    /// page once the function that raised the signal has returned, and
    /// before pages are laid out.
    ///
    /// Out of line: a program with no such signal pays one compare where
    /// requests are carried out.
    #[cold]
    #[inline(never)]
    fn hand_signals_to_hear(&mut self) {
        self.nav.has_signals_to_hear = false;
        for index in 0..self.signals_to_hear.len() {
            if !self.signals_to_hear[index].as_ref().is_some_and(|signals| signals.has_kept) {
                continue;
            }
            let Some(signals) = self.signals_to_hear[index].as_mut() else { continue };
            // The signals to hear leave `kept`, which stays in place
            // and empty: a page that raises one while this page answers
            // (this page called into it) has room to keep it, and it is
            // heard in the next round.
            signals.has_kept = false;
            std::mem::swap(&mut signals.kept, &mut signals.hearing);
            // A box of nothing allocates nothing.
            let mut hearing: Box<dyn std::any::Any> = std::mem::replace(&mut signals.hearing, Box::new(()));
            let id: PageId = PageId::from_index(index);
            if self.stack.contains(id) && self.objects[index].is_some() {
                self.call(id, |page, host| page.hear_signals(host, hearing.as_mut()));
            }
            if let Some(signals) = self.signals_to_hear[index].as_mut() {
                signals.hearing = hearing;
            }
        }
    }

    /// Live page a call for `page_type` reaches (`with_page`): one on
    /// the back stack, topmost first; else any other live page of that
    /// type (a layer, a child page, a cached one, one on its way out).
    ///
    /// Needed because a page closed and opened again within its slide
    /// out is alive twice, the one sliding out and the new one. Found
    /// by order of making, a host wrote its data into the page that
    /// was leaving, and the page on screen showed none.
    fn page_of_type(&self, page_type: TypeId) -> Option<PageId> {
        let is_that_type = |id: &PageId| self.page_type(*id) == Some(page_type);
        self.window.back_stack.iter().rev().copied().find(is_that_type).or_else(|| self.stack.iter().map(|(id, _)| id).find(is_that_type))
    }

    /// Type of client's struct of page `id`.
    fn page_type(&self, id: PageId) -> Option<TypeId> {
        self.objects[id.index()].as_ref().map(|object| object.page_type())
    }

    /// Makes a page from its compiled file and calls its `loaded`. Page
    /// lands on top of draw order. `is_shown_now`: false for page made
    /// ahead of its first open. `parent`: parent page and box of a child
    /// page, written before `loaded` so a signal child page raises there
    /// reaches its parent page (`Host::emit`).
    fn make(&mut self, mut page: Box<dyn PageObject<A>>, is_shown_now: bool, parent: Option<(PageId, NodeId)>, state_of: Option<PageId>) -> PageId {
        let page_ui: PageUi = self.open_page_ui(page.as_mut(), is_shown_now, state_of);
        let id: PageId = self.stack.add(page_ui);
        if self.objects.len() <= id.index() {
            self.objects.resize_with(id.index() + 1, || None);
            self.is_kind_checked.resize(id.index() + 1, false);
            self.has_played_entrances.resize(id.index() + 1, false);
            self.parent_of.resize(id.index() + 1, None);
        }
        self.parent_of[id.index()] = parent;
        self.note_window_of(id);
        // A page before it in this slot may have been warmed.
        #[cfg(feature = "gpu")]
        if let Some(warming) = self.warming.get_mut(id.index()) {
            *warming = PageWarming::default();
        }
        self.set_signals_to_hear(id, page.new_signals_to_hear());
        self.objects[id.index()] = Some(page);
        self.is_kind_checked[id.index()] = false;
        self.has_played_entrances[id.index()] = is_shown_now;
        self.tell_loaded(id);
        id
    }

    /// Calls `Page::loaded` of page `id`.
    fn tell_loaded(&mut self, id: PageId) {
        self.call(id, |page, host| page.loaded(host));
        // Told once its code can be called again.
        #[cfg(feature = "live")]
        if crate::live::is_code_stopped() {
            crate::live::note_not_loaded(id);
        }
    }

    /// Sets where page `id` keeps the signals of other pages until it hears
    /// them (`Host::emit`). The list grows for the first page that hears one:
    /// a program with none never allocates it.
    fn set_signals_to_hear(&mut self, id: PageId, signals: Option<SignalsToHear>) {
        if signals.is_some() && self.signals_to_hear.len() <= id.index() {
            self.signals_to_hear.resize_with(id.index() + 1, || None);
        }
        if let Some(slot) = self.signals_to_hear.get_mut(id.index()) {
            *slot = signals;
        }
    }

    /// The nodes of `page` as its compiled file has them, with all that is
    /// written before the page's `loaded`. `is_shown_now`, `state_of`: as
    /// `make`.
    fn open_page_ui(&mut self, page: &mut dyn PageObject<A>, is_shown_now: bool, state_of: Option<PageId>) -> PageUi {
        #[cfg_attr(not(feature = "live"), allow(unused_mut))]
        let mut nodes: gogo_ui::Page = page.open_page(&mut self.reload, &mut self.assets);
        #[cfg(feature = "live")]
        nodes.leave_room(live_change::ROOM_FOR_NEW_NODES);
        let mut page_ui: PageUi = PageUi::new(nodes);
        // The state of `state_of`, the page it replaces, when both have
        // the same boxes, as a hot reload carries it.
        if let Some(old) = state_of.filter(|old| self.stack.contains(*old)) {
            let old: &PageUi = self.stack.get(old);
            if gogo_ui::reload::same_shape(&old.page, &page_ui.page).is_ok() {
                // The box a tool asked about is the same box.
                page_ui.explain_size_of(old.explained());
                if let Ok(runtime) = old.runtime.carried_to(&old.page, &mut page_ui.page) {
                    page_ui.runtime = runtime;
                }
            }
        }
        page.read_handler_names(&page_ui);
        if page_ui.page.title_bar.is_some() {
            if self.window.has_systems_title_bar {
                crate::title_bar::leave_title_bar_to_system(&mut page_ui);
            }
            if self.facts.window.is_window_maximized {
                crate::title_bar::tell_window_buttons_maximized(&mut page_ui, true);
            }
        }
        // Root's slide moves the page's finished picture (`PageUi::pose`):
        // page is not drawn again on each frame of it.
        page_ui.runtime.is_root_posed_by_host = true;
        // Plays each visible node's `on:show` once. Page nobody sees
        // yet plays them at its first open: they would play unseen.
        if is_shown_now && page.plays_entrances() {
            page_ui.runtime.play_entrances(&page_ui.page);
        }
        page_ui.is_modal = page.takes_every_touch();
        // Screen's facts and language, before page's `loaded`: what
        // page's code writes there is in that language.
        self.platform.apply(&page_ui.page, &mut page_ui.runtime);
        // Which motion the program plays, before page plays the slot
        // it comes in by.
        page_ui.runtime.set_motion(&page_ui.page, self.nav.motion_settings, self.facts.os_motion);
        page_ui.runtime.set_page_transition_tuning(self.nav.page_transition_tuning);
        // The program's theme variant, before page's `loaded` too: a
        // style's format code reads there is in its colors.
        if !self.nav.theme_variant.is_empty() {
            page_ui.runtime.set_theme_variant(&page_ui.page, &self.nav.theme_variant);
        }
        if self.nav.accent.is_some() {
            page_ui.runtime.set_accent(&mut page_ui.page, self.nav.accent);
        }
        page_ui
    }

    /// Frees a page for good.
    fn free(&mut self, id: PageId) {
        door!(self.free_body(id: PageId))
    }

    fn free_body(&mut self, id: PageId) {
        if self.has_pane_views() {
            self.close_pane_views_of(id);
        }
        self.forget_pane_drag_of(id);
        // Its child pages go with it.
        while let Some(child) = self.child_order.iter().copied().find(|child| self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id)) {
            self.free(child);
        }
        self.child_order.retain(|other| *other != id);
        self.parent_of[id.index()] = None;
        // Each list is as long as the highest page that ever needed it.
        if let Some(key) = self.kept_key.get_mut(id.index()) {
            *key = None;
        }
        for list in [&mut self.is_asleep, &mut self.is_box_hidden] {
            if let Some(is_set) = list.get_mut(id.index()) {
                self.sleeper_count -= u32::from(*is_set);
                *is_set = false;
            }
        }
        self.windows.shown_by_pane_window.retain(|other| *other != id);
        self.windows.pages_behind.retain(|other| *other != id);
        self.forget_box_of(id);
        // What was saved of the pages its boxes kept goes with it.
        self.saved_asleep.retain(|saved| saved.parent != id);
        // Pages it keeps off screen go with it too.
        while let Some(kept) = self.kept_off_screen.iter().find(|kept| kept.keeper == id).map(|kept| kept.page) {
            self.free(kept);
        }
        self.kept_off_screen.retain(|kept| kept.page != id);
        self.window.on_their_way.retain(|moving| moving.page != id);
        // What waits for its exit starts at the next `end_ways`.
        self.window.waiting_to_enter.retain(|waiting| waiting.page != id);
        self.window.shared_flights.retain(|flight| flight.entering != id && flight.exiting != id);
        self.release_pictures_of(id);
        self.stack.remove(id);
        let object: Option<Box<dyn PageObject<A>>> = self.objects[id.index()].take();
        call_project((), || drop(object));
        // A page made later may take its id: an answer for this page
        // must not reach that one.
        self.platform_asks.forget(id);
        self.forget_stand_in(id);
        self.files_asks.forget(id);
        if let Some(slot) = self.signals_to_hear.get_mut(id.index()) {
            *slot = None;
        }
        self.has_freed_a_page = true;
    }

    /// Has the next GPU frame let go of the pictures and textures the code of
    /// page `id` made, with the ones it took off its Surfaces since the last
    /// GPU frame: nobody else knows their keys.
    fn release_pictures_of(&mut self, id: PageId) {
        let page_ui: &PageUi = self.stack.get(id);
        self.code_pictures_to_release.extend(page_ui.code_pictures.iter().filter_map(|picture| picture.key));
        #[cfg(feature = "gpu")]
        {
            self.pictures_to_release.extend(page_ui.picture_textures.iter().filter_map(|picture| picture.key).chain(page_ui.cleared_pictures.1.iter().copied()).chain(page_ui.strip_picture));
            self.code_pictures_to_release.extend(page_ui.cleared_pictures.0.iter().copied());
        }
    }

    /// Page on screen leaves unasked, `fresh` opens in its place.
    fn replace(&mut self, fresh: Box<dyn PageObject<A>>) {
        self.end_ways_now(None);
        let leaving: PageId = self.window.back_stack.pop().expect("a program has a first page");
        self.assets.note_mouse_capture_news();
        let exiting: Option<PageId> = self.start_replaced_leave(leaving).then_some(leaving);
        let id: PageId = self.open(fresh, Arrival::Plays, None, exiting);
        self.stay_under(leaving, id);
        self.end_ways();
        self.order_drawn_pages();
    }

    /// True for page whose file names a `page_transition`. A page with
    /// none comes and goes at once, and the page under it does not move
    /// for it: its `forward_exit` and `back_enter` do not play.
    ///
    /// Needed so a page that is there at once shows over a page that
    /// stands still: an effect page opened from a list came and went at
    /// once, and the list must not slide in after it.
    pub(super) fn has_page_transition(&self, id: PageId) -> bool {
        let page_ui: &PageUi = self.stack.get(id);
        page_ui.runtime.page_transition(&page_ui.page).is_some()
    }

    /// True while `slot` of the `page_transition` of page `id` plays.
    fn is_way_playing(&self, id: PageId, slot: PageSlot) -> bool {
        let page_ui: &PageUi = self.stack.get(id);
        page_ui.runtime.is_page_slot_playing(&page_ui.page, slot)
    }

    /// Plays `slot` of the `page_transition` of page `id`, and notes
    /// page as on `way` for as long as it plays, in place of a way page
    /// was on.
    ///
    /// Returns false for page with no `page_transition` and for an
    /// empty slot: nothing plays, and page is on no way.
    fn start_way(&mut self, id: PageId, way: Way, slot: PageSlot) -> bool {
        let page_ui: &mut PageUi = self.stack.get_mut(id);
        // On Back: the press that opened the page that leaves
        // (`PageUi::back_press`), not the press on a back button.
        let in_window: Option<PointEpx> = if matches!(slot, PageSlot::BackExit | PageSlot::BackEnter) { page_ui.back_press } else { self.window.pressed_at };
        let pressed_at: Option<PointEpx> = in_window.map(|at| page_ui.to_page(at));
        let is_playing: bool = page_ui.runtime.play_page_slot(&page_ui.page, slot, pressed_at);
        self.window.on_their_way.retain(|moving| moving.page != id);
        if is_playing {
            self.window.on_their_way.push(PageOnItsWay { page: id, way, slot, stays_under: None });
        }
        is_playing
    }

    /// Page `id` starts its way out as another page takes its place:
    /// its field lets go of the caret, its `forward_exit` plays. Page
    /// stays on its way until `stay_under` names the page that took
    /// its place, even with nothing to play.
    ///
    /// Returns true when the slot plays.
    fn start_replaced_leave(&mut self, id: PageId) -> bool {
        self.drop_focus_with_children(id, FocusToDrop::Any);
        let is_playing: bool = self.start_way(id, Way::Leaves, PageSlot::ForwardExit);
        if !is_playing {
            self.window.on_their_way.push(PageOnItsWay { page: id, way: Way::Leaves, slot: PageSlot::ForwardExit, stays_under: None });
        }
        is_playing
    }

    /// Page `leaving`, on its way out by `start_replaced_leave`, stays
    /// drawn under page `fresh` until that one is in place. Nothing for
    /// a cached page that `fresh` took over: it is the same page.
    fn stay_under(&mut self, leaving: PageId, fresh: PageId) {
        if let Some(moving) = self.window.on_their_way.iter_mut().find(|moving| moving.page == leaving && moving.way == Way::Leaves) {
            moving.stays_under = Some(fresh);
        }
    }

    /// True once the way of `moving` is over: its slot has played to
    /// its end. A page that stays under another (`stay_under`) goes
    /// once that one is in place, and at once when that one hides it.
    fn is_way_over(&self, moving: &PageOnItsWay) -> bool {
        // A page whose shared item is held, or flies to the page that
        // comes, stays until that flight is over: the item is its box.
        if self.window.shared_flights.iter().any(|flight| flight.exiting == moving.page) {
            return false;
        }
        let is_playing: bool = self.is_way_playing(moving.page, moving.slot);
        match moving.stays_under {
            None => !is_playing,
            Some(over) => {
                let is_over_arriving: bool = self.window.on_their_way.iter().any(|other| other.page == over && other.way == Way::ComesIn) || self.is_waiting_to_enter(over, None);
                !is_over_arriving && (!is_playing || self.page_covers_screen(over) || !self.has_page_transition(over))
            }
        }
    }

    /// Page `id` comes onto screen by `slot`: at once, or once the exit
    /// of page `exiting` is over, when that page's slot says
    /// `wait_for_completion=true`. Until then page `id` is not drawn.
    ///
    /// Returns true when page is on its way, or waits to be.
    fn start_enter(&mut self, id: PageId, way: Way, slot: PageSlot, exiting: Option<PageId>) -> bool {
        let waits_for: Option<PageId> = exiting.filter(|_| self.has_page_transition(id)).filter(|exiting| {
            self.window.on_their_way.iter().any(|moving| {
                let page_ui: &PageUi = self.stack.get(moving.page);
                moving.page == *exiting && moving.slot.is_exit() && page_ui.runtime.must_page_slot_complete_first(&page_ui.page, moving.slot)
            })
        });
        self.window.waiting_to_enter.retain(|waiting| waiting.page != id);
        match waits_for {
            Some(exiting) => {
                self.window.on_their_way.retain(|moving| moving.page != id);
                self.window.waiting_to_enter.push(WaitingEnter { page: id, way, slot, exiting });
                true
            }
            None => self.start_way(id, way, slot),
        }
    }

    /// True for page that comes onto screen once another page's exit is
    /// over. `way`: only when it waits to come that way.
    fn is_waiting_to_enter(&self, id: PageId, way: Option<Way>) -> bool {
        self.window.waiting_to_enter.iter().any(|waiting| waiting.page == id && way.is_none_or(|way| waiting.way == way))
    }

    /// Page on its way out that `fresh` shows again, in place of a new
    /// page (`live_page_for`): a cached page of its type.
    fn leaving_page_for(&self, fresh: &dyn PageObject<A>) -> Option<PageId> {
        if !fresh.is_cached_page() {
            return None;
        }
        let page_type: TypeId = fresh.page_type();
        self.window.on_their_way.iter().filter(|moving| moving.way == Way::Leaves).map(|moving| moving.page).find(|id| self.page_type(*id) == Some(page_type))
    }

    /// Takes every page that is on its way to the end of that way, in
    /// this call: what leaves is off screen, what comes in is in place,
    /// and a page that waited for an exit is in place too. `keep`: a
    /// page that leaves and stays on its way, for the open that shows
    /// it again (`leaving_page_for`).
    ///
    /// Needed when the person goes on while a transition plays: the
    /// next one starts from pages that have arrived. Else a page caught
    /// half way would jump to where its next slot starts.
    ///
    /// `keep` is needed for a cached page opened again while it leaves:
    /// taken to its end it would hear `left` and be asked whether it
    /// stays cached, for a page that never left the screen.
    fn end_ways_now(&mut self, keep: Option<PageId>) {
        // No flight holds a page back: each page is at its end, and an
        // item that was held is a box of its page again when that page
        // next comes onto screen.
        self.window.shared_flights.clear();
        // A page that waited for the exit of `keep` comes in now: that
        // exit ends as its page opens again.
        while let Some(at) = self.window.waiting_to_enter.iter().position(|waiting| Some(waiting.exiting) == keep) {
            let WaitingEnter { page, way, slot, .. } = self.window.waiting_to_enter.remove(at);
            if !self.start_way(page, way, slot) {
                self.end_way(PageOnItsWay { page, way, slot, stays_under: None });
            }
        }
        // A page that waited starts as its exit ends, and is ended in
        // the next round.
        while self.window.on_their_way.iter().any(|moving| Some(moving.page) != keep) || !self.window.waiting_to_enter.is_empty() {
            for at in 0..self.window.on_their_way.len() {
                let id: PageId = self.window.on_their_way[at].page;
                if Some(id) == keep {
                    continue;
                }
                let PageUi { page, runtime, .. } = self.stack.get_mut(id);
                runtime.end_page_slots_now(page);
            }
            if !self.end_ways() {
                break;
            }
        }
    }

    /// Pairs page `entering`, which comes by `slot`, with page
    /// `exiting`: for each `page_shared_as=` label both carry, the box
    /// of `exiting` is held lit from now on, and `entering` is handed
    /// where it is. Nothing when `slot` of `entering` has no
    /// `each page_shared_item { fly }`, when page transitions are off,
    /// or when `exiting` shows no box of such a label.
    ///
    /// The flights start when `entering` plays `slot`, which may be
    /// after the exit of `exiting` (`follow_shared_flights`).
    fn pair_shared_items(&mut self, entering: PageId, slot: PageSlot, exiting: PageId) {
        if entering == exiting {
            return;
        }
        let (comes, leaves): (&PageUi, &PageUi) = (self.stack.get(entering), self.stack.get(exiting));
        if comes.runtime.page_shared_fly(&comes.page, slot).is_none() {
            return;
        }
        // The labels both pages carry, by name: each page has its own
        // ids for them.
        let mut labels: Vec<StrId> = Vec::new();
        leaves.page.page_shared_labels(&mut labels);
        let mut theirs: Vec<StrId> = Vec::new();
        comes.page.page_shared_labels(&mut theirs);
        let pairs: Vec<(StrId, StrId)> = labels.iter().filter_map(|label| theirs.iter().find(|their| comes.page.str(**their) == leaves.page.str(*label)).map(|their| (*label, *their))).collect();
        if pairs.is_empty() {
            return;
        }
        labels.clear();
        labels.extend(pairs.iter().map(|(label, _)| *label));
        let pressed_at: Option<PointEpx> = self.window.pressed_at.map(|at| leaves.to_page(at));
        let mut held: Vec<(StrId, RectEpx)> = Vec::new();
        let leaves: &mut PageUi = self.stack.get_mut(exiting);
        // Where a Label's text and an Image's picture are drawn in its
        // box: the item flies by that box.
        let measure: crate::pages::PageMeasure<'_> = self.assets.page_measure(leaves.laid_out_px_per_epx());
        leaves.runtime.hold_page_shared_items(&leaves.page, &labels, pressed_at, &measure, &mut held);
        if held.is_empty() {
            return;
        }
        // Each box as the window shows it, then as the other page's
        // layout has it.
        let in_window: Vec<(StrId, RectEpx)> = held.iter().map(|(label, rect)| (*label, rect_between(*rect, |at| leaves.to_window(at)))).collect();
        let comes: &mut PageUi = self.stack.get_mut(entering);
        let from: Vec<(StrId, RectEpx)> = in_window.iter().filter_map(|(label, rect)| pairs.iter().find(|(own, _)| own == label).map(|(_, their)| (*their, rect_between(*rect, |at| comes.to_page(at))))).collect();
        comes.runtime.set_page_shared_boxes(&from);
        self.window.shared_flights.retain(|flight| flight.entering != entering && flight.exiting != exiting);
        self.window.shared_flights.push(SharedFlight { entering, slot, exiting, is_out_started: false });
    }

    /// Carries each pair of pages on: once the page that comes has
    /// started its shared items, the held items of the page that
    /// leaves fly to where those rest. A pair is over when that flight
    /// is, or when the page that comes plays no slot after all.
    fn follow_shared_flights(&mut self) {
        let mut at: usize = 0;
        while at < self.window.shared_flights.len() {
            let SharedFlight { entering, slot, exiting, is_out_started } = self.window.shared_flights[at];
            if is_out_started {
                if self.stack.get(exiting).runtime.is_page_shared_flight_playing() {
                    at += 1;
                } else {
                    self.window.shared_flights.remove(at);
                }
                continue;
            }
            let mut arrivals: Vec<(StrId, RectEpx)> = Vec::new();
            let comes: &mut PageUi = self.stack.get_mut(entering);
            if !comes.runtime.take_page_shared_arrivals(&mut arrivals) {
                // Not started yet: it waits for an exit, or for its
                // first layout. A page that is on no way any more
                // never starts: the held items are let go.
                let is_still_coming: bool = self.window.on_their_way.iter().any(|moving| moving.page == entering) || self.is_waiting_to_enter(entering, None);
                if is_still_coming {
                    at += 1;
                } else {
                    let leaves: &mut PageUi = self.stack.get_mut(exiting);
                    leaves.runtime.fly_page_shared_items_out(&leaves.page, &[], 0.0, 0.0, gogo_ui::Easing::LINEAR);
                    self.window.shared_flights.remove(at);
                }
                continue;
            }
            let comes: &PageUi = self.stack.get(entering);
            let (seconds, easing): (f32, gogo_ui::Easing) = comes.runtime.page_shared_fly(&comes.page, slot).unwrap_or((0.0, gogo_ui::Easing::LINEAR));
            // The flights in have played a frame by now.
            let starts_in: f32 = comes.runtime.page_shared_flight_starts_in();
            let in_window: Vec<(&str, RectEpx)> = arrivals.iter().map(|(label, rect)| (comes.page.str(*label), rect_between(*rect, |at| comes.to_window(at)))).collect();
            let leaves: &PageUi = self.stack.get(exiting);
            let mut labels: Vec<StrId> = Vec::new();
            leaves.page.page_shared_labels(&mut labels);
            let to: Vec<(StrId, RectEpx)> = in_window.iter().filter_map(|(name, rect)| labels.iter().find(|label| leaves.page.str(**label) == *name).map(|label| (*label, rect_between(*rect, |at| leaves.to_page(at))))).collect();
            let leaves: &mut PageUi = self.stack.get_mut(exiting);
            leaves.runtime.fly_page_shared_items_out(&leaves.page, &to, starts_in, seconds, easing);
            self.window.shared_flights[at].is_out_started = true;
            at += 1;
        }
    }

    /// Page `id` starts its way out by `slot`: its field lets go of the
    /// caret (`drop_focus_with_children`), the slot plays. Page with no
    /// `page_transition`, or with that slot empty, is off screen at once
    /// (`end_leave`).
    ///
    /// Returns true while page is on its way out.
    fn start_leave(&mut self, id: PageId, slot: PageSlot) -> bool {
        self.drop_focus_with_children(id, FocusToDrop::Any);
        if self.start_way(id, Way::Leaves, slot) {
            return true;
        }
        self.end_leave(id);
        false
    }

    /// Takes keyboard focus from page `id` and its child pages, as a tap
    /// beside a field does: field whose text changed since it took the
    /// caret commits, and its page hears the `change`. `which` says
    /// whether any node lets go of it, or a field alone.
    ///
    /// Needed when a page leaves, and when another page opens over it:
    /// a field holds the caret only on page on top. Else a cached page,
    /// or one a fullscreen page covered, comes back with its caret and
    /// an on-screen keyboard rises with no tap; under a dialog, typing
    /// goes into field under it. Page hears an edit it never committed
    /// with Enter, before its `left` or `covered`.
    fn drop_focus_with_children(&mut self, id: PageId, which: FocusToDrop) {
        self.drop_focus_of(id, which);
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) {
                self.drop_focus_with_children(child, which);
            }
        }
    }

    /// Takes keyboard focus from page `id` alone
    /// (`drop_focus_with_children`).
    fn drop_focus_of(&mut self, id: PageId, which: FocusToDrop) {
        let page_ui: &mut PageUi = self.stack.get_mut(id);
        let is_dropped: bool = match which {
            FocusToDrop::Any => page_ui.input.focused().is_some(),
            FocusToDrop::Caret => page_ui.runtime.caret.is_some(),
        };
        if is_dropped {
            let events: EventList = page_ui.input.focus_on(&page_ui.page, &mut page_ui.runtime, page_ui.kept.frame(), None);
            // Not `hand_events`: a leave or an open is carried out among
            // requests, or right before them (`Program::go`), and what
            // page asks now is carried out after them.
            for event in events.iter() {
                self.call(id, |page, host| page.handle(host, event));
            }
        }
    }

    /// Page `id` is off screen for good: its `left`, then cached page
    /// that says it stays (`CachedPage::stays_cached`) is cached, any
    /// other page freed.
    fn end_leave(&mut self, id: PageId) {
        self.call_with_every_child(id, |page, host| page.left(host));
        let stays_cached: bool = self.nav.is_page_cache_enabled && self.objects[id.index()].as_ref().is_some_and(|object| object.is_cached_page() && call_project(false, || object.stays_cached(&self.app)));
        if stays_cached {
            self.take_out_of_box(id);
            self.order_remove_with_children(id);
            self.cached.push(id);
        } else {
            self.free(id);
        }
    }

    /// Opens `fresh` over page on screen, which lets go of the caret
    /// (`drop_focus_with_children`) and hears `covered` first, with its
    /// child pages (`Page::covered`). A button of it keeps its focus.
    ///
    /// Needed for `Nav::go` and `Program::go` only: `Nav::replace` opens
    /// a page in place of the one on screen, and the page under that one
    /// is still covered.
    fn open_over_top(&mut self, fresh: Box<dyn PageObject<A>>, arrival: Arrival) {
        let shown_again: Option<PageId> = self.leaving_page_for(&*fresh);
        self.end_ways_now(shown_again);
        let under: Option<PageId> = self.window.back_stack.last().copied();
        if let Some(under) = under {
            self.close_menu();
            self.drop_focus_with_children(under, FocusToDrop::Caret);
            self.call_with_children(under, |page, host| page.covered(host));
        }
        self.open(fresh, arrival, under, under);
    }

    /// Opens `fresh` over page on screen (`live_page_for`).
    ///
    /// `covered`: page it opens over, which plays its `forward_exit`
    /// when `fresh` is fullscreen. `exiting`: page whose exit `fresh`
    /// waits for, when that page's slot says so.
    ///
    /// Returns the page's id.
    fn open(&mut self, fresh: Box<dyn PageObject<A>>, arrival: Arrival, covered: Option<PageId>, exiting: Option<PageId>) -> PageId {
        let id: PageId = self.live_page_for(fresh, arrival, None);
        self.window.back_stack.push(id);
        self.assets.note_mouse_capture_news();
        self.window.arrived = None;
        if arrival == Arrival::Plays {
            // Before either page plays a slot: a shared item that is
            // held takes no part in its page's exit.
            self.stack.get_mut(id).opened_at = self.window.pressed_at;
            if let Some(other) = covered.or(exiting) {
                self.pair_shared_items(id, PageSlot::ForwardEnter, other);
            }
            if let Some(covered) = covered.filter(|_| self.is_fullscreen(id) && self.has_page_transition(id)) {
                self.start_way(covered, Way::IsCovered, PageSlot::ForwardExit);
            }
            self.start_enter(id, Way::ComesIn, PageSlot::ForwardEnter, exiting);
        }
        self.order_drawn_pages();
        self.call_with_children(id, |page, host| page.show(host));
        id
    }

    /// The live page that shows `fresh`. Cached page of that type, or one
    /// still on its way out, shows again and takes `fresh` over. Its
    /// nodes' `on:show` play at its first open, as a new page's do, unless
    /// `arrival` says it is in place at once. `parent`: the box it opens in, and its page.
    fn live_page_for(&mut self, fresh: Box<dyn PageObject<A>>, arrival: Arrival, parent: Option<(PageId, NodeId)>) -> PageId {
        let cached: Option<PageId> = if fresh.is_cached_page() {
            let page_type: TypeId = fresh.page_type();
            let leaving = self.window.on_their_way.iter().filter(|moving| moving.way == Way::Leaves).map(|moving| moving.page);
            self.cached.iter().copied().chain(leaving).find(|id| self.page_type(*id) == Some(page_type))
        } else {
            None
        };
        match cached {
            Some(id) => {
                self.cached.retain(|other| *other != id);
                self.window.on_their_way.retain(|moving| moving.page != id);
                self.take_out_of_box(id);
                self.parent_of[id.index()] = parent;
                let object: &mut Box<dyn PageObject<A>> = self.objects[id.index()].as_mut().expect("a live page has its struct");
                call_project((), || object.reopened(fresh.into_page()));
                let has_played_entrances: bool = std::mem::replace(&mut self.has_played_entrances[id.index()], true);
                let page_ui: &mut PageUi = self.stack.get_mut(id);
                // Page that was on its way out stops there, and comes
                // in anew: its enter slot starts from page at rest.
                if arrival == Arrival::Plays && !has_played_entrances {
                    page_ui.runtime.play_entrances(&page_ui.page);
                }
                id
            }
            None => {
                let id: PageId = self.make(fresh, arrival == Arrival::Plays, parent, None);
                if arrival == Arrival::InPlace {
                    // Its nodes never play their `on:show`: the page was
                    // on screen when the user left the program.
                    self.has_played_entrances[id.index()] = true;
                }
                id
            }
        }
    }

    /// Makes a cached page ahead of its first open. Its nodes play
    /// their `on:show` at that open.
    fn preload(&mut self, page: Box<dyn PageObject<A>>) {
        let page_type: TypeId = page.page_type();
        let is_alive: bool = (0..self.objects.len()).any(|i| self.objects[i].as_ref().is_some_and(|object| object.page_type() == page_type));
        if !self.nav.is_page_cache_enabled || is_alive {
            return;
        }
        let id: PageId = self.make(page, false, None, None);
        self.order_remove_with_children(id);
        self.cached.push(id);
    }

    /// One back request, without what the asked page asks for in turn.
    ///
    /// A Popup that shows on page on screen, or on a child page of it,
    /// takes the request first: the topmost one is hidden
    /// (`Input::hide_top_popup`), and page on screen is told in place of
    /// asked (`Page::back_closed_popup`).
    ///
    /// `asker`: the page whose code asked, `None` for the back key.
    fn back_once(&mut self, asker: Option<PageId>) -> bool {
        let top: PageId = self.top();
        if self.hide_top_popup(top) {
            self.call(top, |page, host| page.back_closed_popup(host));
            return true;
        }
        if let Some(opened) = self.opened_page_for_back(top, asker) {
            if self.call(opened, |page, host| page.back(host)) == Back::Leave {
                self.leave_inside(opened);
            }
            return true;
        }
        match self.call(top, |page, host| page.back(host)) {
            Back::Stay => true,
            Back::Leave => self.leave() || self.close_window_on_back(),
        }
    }

    /// Asks the child page that has the keyboard, then each page that
    /// holds it, out to `top` or to a page opened in a box (neither is
    /// asked here: `back_once` does), whether back is theirs.
    ///
    /// Needed so a panel a child page opened closes at back while it has
    /// the keyboard: a find bar in a page shown in a tab closes at Esc.
    ///
    /// Returns true when one said `Back::Stay`.
    fn back_to_focused(&mut self, top: PageId) -> bool {
        let mut at: Option<PageId> = self.stack.focused().filter(|id| *id != top && self.parent_of[id.index()].is_some());
        let opened: Option<PageId> = self.opened_page_for_back(top, None);
        while let Some(id) = at.filter(|id| *id != top && Some(*id) != opened) {
            if self.call(id, |page, host| page.back(host)) == Back::Stay {
                return true;
            }
            at = self.parent_of[id.index()].map(|(parent, _)| parent);
        }
        false
    }

    /// Hides the topmost Popup that shows on `top` or on a child page
    /// of it, the child page set last first, and hands that page what
    /// hiding it raised (a Check's `on:change=`).
    ///
    /// Needed so back closes a menu before it leaves the page, on every
    /// page, with no code in any of them.
    ///
    /// Returns true when it hid one.
    fn hide_top_popup(&mut self, top: PageId) -> bool {
        let child_count: usize = self.child_order.len();
        for at in (0..=child_count).rev() {
            let id: PageId = if at == child_count {
                // Asked last: `top` itself, under its child pages.
                top
            } else {
                let child: PageId = self.child_order[at];
                if !self.parent_of[child.index()].is_some_and(|(parent, _)| parent == top) || is_set(&self.is_asleep, child) || is_set(&self.is_passed, child) {
                    continue;
                }
                child
            };
            let PageUi { page, runtime, input, .. } = self.stack.get_mut(id);
            if page.popups.is_empty() {
                continue;
            }
            if let Some(events) = input.hide_top_popup(page, runtime) {
                for event in events.iter() {
                    self.call(id, |page, host| page.handle(host, event));
                }
                return true;
            }
        }
        false
    }

    /// Page on screen leaves, page before it shows.
    ///
    /// Returns false for first page: none before it.
    fn leave(&mut self) -> bool {
        if self.window.back_stack.len() < 2 {
            return false;
        }
        self.end_ways_now(None);
        let leaving: PageId = self.window.back_stack.pop().expect("two pages");
        self.assets.note_mouse_capture_news();
        let revealed: PageId = self.top();
        // Read before the page leaves: one gone at once is freed.
        let does_revealed_come_back: bool = self.is_fullscreen(leaving) && self.has_page_transition(leaving);
        // Before either page plays a slot: a shared item that is held
        // takes no part in its page's exit, and that page stays until
        // the item has flown.
        if does_revealed_come_back {
            self.pair_shared_items(revealed, PageSlot::BackEnter, leaving);
        }
        self.note_back_press(leaving, revealed);
        let exiting: Option<PageId> = self.start_leave(leaving, PageSlot::BackExit).then_some(leaving);
        // Page under a fullscreen page comes back onto screen: with
        // that page's exit, or after it when its slot says so. Under an
        // overlay it never left the screen, and under a page with no
        // `page_transition` it never moved.
        if does_revealed_come_back {
            self.start_enter(revealed, Way::ComesBack, PageSlot::BackEnter, exiting);
        }
        self.order_drawn_pages();
        self.call_with_children(revealed, |page, host| page.show(host));
        true
    }

    /// What the end of a way brings: page that was leaving hears `left`,
    /// then is cached or freed; page that came in hides what is under it in
    /// its box.
    fn end_way(&mut self, ended: PageOnItsWay) {
        match ended.way {
            Way::Leaves => self.end_leave(ended.page),
            Way::ComesIn => self.rest_under(ended.page),
            Way::ComesBack | Way::IsCovered => {}
            // Its exit is over: it hears that it is out of sight, and
            // comes in by the enter of the same way. Over after that.
            Way::PlaysAgain => {
                let enter: Option<PageSlot> = match ended.slot {
                    PageSlot::ForwardExit => Some(PageSlot::ForwardEnter),
                    PageSlot::BackExit => Some(PageSlot::BackEnter),
                    PageSlot::ForwardEnter | PageSlot::BackEnter => None,
                };
                if let Some(enter) = enter {
                    self.call(ended.page, |page, host| page.out_for_replay(host));
                    self.start_way(ended.page, Way::PlaysAgain, enter);
                }
            }
        }
    }

    /// Page `leaving` goes back and page `revealed` shows again: the
    /// back slots of both play from the press that opened `leaving`
    /// (`PageUi::back_press`).
    pub(super) fn note_back_press(&mut self, leaving: PageId, revealed: PageId) {
        let opened_at: Option<PointEpx> = self.stack.get(leaving).opened_at;
        self.stack.get_mut(leaving).back_press = opened_at;
        self.stack.get_mut(revealed).back_press = opened_at;
    }

    /// Page `asker`, or the page on top in its box `node`, plays its
    /// `page_transition` again where it stands
    /// (`Nav::replay_page_transition`): its exit of `direction` now,
    /// its enter when that is over (`end_way`). A transition that
    /// still plays, in the window or in the page's box, ends first.
    fn replay_page_transition(&mut self, asker: PageId, node: Option<NodeId>, direction: crate::PageDirection) {
        if !self.stack.contains(asker) {
            return; // asking page was freed before its request's turn
        }
        let id: PageId = match node {
            Some(node) => match self.child_at(asker, node) {
                Some(top) => top,
                None => return,
            },
            None => asker,
        };
        match self.parent_of[id.index()] {
            Some((parent, node)) => self.end_ways_in(parent, node),
            None => self.end_ways_now(None),
        }
        // A wave from the press of a back slot starts where the page
        // was opened from (`note_back_press`).
        self.note_back_press(id, id);
        let (exit, enter): (PageSlot, PageSlot) = direction.slots();
        if !self.start_way(id, Way::PlaysAgain, exit) {
            self.call(id, |page, host| page.out_for_replay(host));
            self.start_way(id, Way::PlaysAgain, enter);
        }
        self.order_drawn_pages();
    }

    /// Ends the way of each page whose slot is over (`end_way`), and
    /// starts each page that waited for such an exit on its own way.
    ///
    /// Returns true when a way ended, or a page that waited started.
    fn end_ways(&mut self) -> bool {
        // Every frame asks: most have no page on its way.
        if self.window.on_their_way.is_empty() && self.window.waiting_to_enter.is_empty() {
            return false;
        }
        let mut has_ended: bool = false;
        while let Some(at) = (0..self.window.on_their_way.len()).find(|i| self.is_way_over(&self.window.on_their_way[*i])) {
            let ended: PageOnItsWay = self.window.on_their_way.remove(at);
            has_ended = true;
            self.end_way(ended);
        }
        // The exit is over, or its page is gone. A page that stays
        // under the one that waits is still on its way: its slot says.
        while let Some(at) = self.window.waiting_to_enter.iter().position(|waiting| !self.window.on_their_way.iter().any(|moving| moving.page == waiting.exiting && self.is_way_playing(moving.page, moving.slot))) {
            let WaitingEnter { page, way, slot, .. } = self.window.waiting_to_enter.remove(at);
            has_ended = true;
            if !self.start_way(page, way, slot) {
                self.end_way(PageOnItsWay { page, way, slot, stays_under: None });
            }
        }
        if has_ended {
            // A fullscreen page in place now covers what is under it.
            self.order_drawn_pages();
        }
        has_ended
    }

    /// True when page `id` hides everything under it: fullscreen page
    /// that is not on its way in. While it comes in it is moved or
    /// see-through, so the page it opens over shows under it.
    ///
    /// A page that another page opens over (`Way::IsCovered`), and one
    /// that comes back as that page leaves (`Way::ComesBack`), still
    /// hides what is under it, though its own slot may turn it or fade
    /// it: the two pages of a transition are the only ones a person
    /// sees, over the window's own color. Else the page under both
    /// would show through for as long as they move, a page nobody went
    /// to.
    ///
    /// So does a page that plays its transition again
    /// (`Way::PlaysAgain`): it stays where it is, and no other page is
    /// part of that.
    ///
    /// A page drawn on the backdrop counts too: it hides the pages under
    /// it, and `topmost_on_backdrop` says the backdrop page still shows.
    fn page_covers_screen(&self, id: PageId) -> bool {
        self.is_fullscreen(id) && !self.window.on_their_way.iter().any(|moving| moving.page == id && !matches!(moving.way, Way::IsCovered | Way::ComesBack | Way::PlaysAgain)) && !self.is_waiting_to_enter(id, Some(Way::ComesIn))
    }

    /// True when page's file says `backdrop`.
    fn is_on_backdrop(&self, id: PageId) -> bool {
        self.stack.get(id).page.has_backdrop
    }

    /// Place on back stack of topmost page that covers the screen.
    fn topmost_covering(&self) -> Option<usize> {
        (0..self.window.back_stack.len()).rev().find(|i| self.page_covers_screen(self.window.back_stack[*i]))
    }

    /// Place on back stack of topmost page that hides the backdrop page,
    /// and what a host draws under the program. As `topmost_covering`,
    /// but while a page drawn on the backdrop leaves, the page that comes
    /// back hides neither.
    ///
    /// Needed because the leaving page showed the backdrop at rest: it
    /// keeps it until it is off screen, and the page that comes back
    /// fades in over it. Hidden at once, the leaving page slid out over
    /// the window's own color.
    fn topmost_hiding_backdrop(&self) -> Option<usize> {
        let is_page_on_backdrop_leaving: bool = self.window.on_their_way.iter().any(|moving| moving.way == Way::Leaves && self.is_on_backdrop(moving.page));
        (0..self.window.back_stack.len()).rev().find(|i| {
            let id: PageId = self.window.back_stack[*i];
            let is_coming_back: bool = is_page_on_backdrop_leaving && self.window.on_their_way.iter().any(|moving| moving.page == id && moving.way == Way::ComesBack);
            self.page_covers_screen(id) && !is_coming_back
        })
    }

    /// Place on back stack of topmost page drawn on the backdrop, in
    /// place or on its way in.
    ///
    /// Needed because such a page is drawn straight on backdrop page:
    /// pages under it would lie between the two, so from its first
    /// frame they are not drawn.
    fn topmost_on_backdrop(&self) -> Option<usize> {
        (0..self.window.back_stack.len()).rev().find(|i| self.is_on_backdrop(self.window.back_stack[*i]))
    }

    /// Puts into draw order what shows: backdrop page while a drawn page
    /// is on it, back stack pages from topmost covering page or topmost
    /// page on the backdrop up, then pages on their way out, then
    /// layers.
    ///
    /// Needed so a page under a fullscreen page costs no drawing, a
    /// page under an overlay keeps showing, and backdrop page is drawn
    /// once, under everything, only while a page shows it.
    fn order_drawn_pages(&mut self) {
        // A page that comes into draw order may have been laid out while
        // it was not drawn: next frame looks for its `after_layout`.
        self.assets.note_layout_ran();
        let topmost_covering: Option<usize> = self.topmost_covering();
        let topmost_on_backdrop: Option<usize> = self.topmost_on_backdrop();
        let lowest_drawn: usize = topmost_covering.max(topmost_on_backdrop).unwrap_or(0);
        self.window.backdrop_hearer = topmost_on_backdrop.map(|place| (self.window.back_stack[place], ROOT));
        if let Some(backdrop) = self.window.backdrop {
            // A page on the backdrop that leaves keeps it drawn until
            // it is off screen: page that comes back shows over it.
            let is_page_on_backdrop_leaving: bool = self.window.on_their_way.iter().any(|moving| moving.way == Way::Leaves && self.is_on_backdrop(moving.page));
            let is_backdrop_covered: bool = self.topmost_hiding_backdrop() > topmost_on_backdrop;
            self.window.is_backdrop_shown = !is_backdrop_covered && (topmost_on_backdrop.is_some() || is_page_on_backdrop_leaving);
            if self.window.is_backdrop_shown {
                // First of this pass: every page ordered after it lands above.
                self.order_top_with_children(backdrop);
            } else {
                self.order_remove_with_children(backdrop);
            }
            // Where it shows: the box the topmost page on it names
            // (`backdrop in=<box>`), else the whole window. A page that
            // leaves is off the back stack, so it no longer says.
            let in_box: Option<(PageId, NodeId)> = topmost_on_backdrop.and_then(|place| {
                let on_it: PageId = self.window.back_stack[place];
                self.stack.get(on_it).page.backdrop_in.map(|node| (on_it, node))
            });
            if in_box.is_none() && self.window.backdrop_box.is_some() {
                self.stack.get_mut(backdrop).viewport = None;
            }
            self.window.backdrop_box = in_box;
        }
        for i in 0..self.window.back_stack.len() {
            let id: PageId = self.window.back_stack[i];
            // A page that waits for another's exit shows once it starts.
            // The page it took the place of, under it.
            for at in 0..self.window.on_their_way.len() {
                if self.window.on_their_way[at].stays_under == Some(id) {
                    let replaced: PageId = self.window.on_their_way[at].page;
                    self.order_top_with_children(replaced);
                }
            }
            if i < lowest_drawn || self.is_waiting_to_enter(id, None) {
                self.order_remove_with_children(id);
            } else {
                self.order_top_with_children(id);
            }
        }
        for i in 0..self.window.on_their_way.len() {
            if self.window.on_their_way[i].way == Way::Leaves && self.window.on_their_way[i].stays_under.is_none() {
                let leaving: PageId = self.window.on_their_way[i].page;
                self.order_top_with_children(leaving);
            }
        }
        for i in 0..self.window.layers.len() {
            let layer: PageId = self.window.layers[i];
            self.order_top_with_children(layer);
        }
    }

    /// Debug build: compares `KIND` of each page that has a page under it
    /// with its picture, once, at its first still frame.
    ///
    /// Needed because a wrong `KIND` shows late or never: fullscreen page
    /// with see-through root leaves a hole where page under it was, and
    /// overlay with opaque root makes engine draw a page nobody sees.
    ///
    /// WARNING: panics for fullscreen page whose root does not cover the
    /// window, unless a `Surface` of the page covers it: the program's
    /// code draws there, and gogo cannot see what. First page's `KIND`
    /// is not checked: nothing is under it.
    ///
    /// WARNING: panics too for page whose file says `backdrop` while
    /// the program has no backdrop page (nothing would be drawn under
    /// it), and for such a page that says `PageKind::Overlay`.
    #[cfg(debug_assertions)]
    fn check_page_kinds(&mut self) {
        // The pages opened in a box too: each hides what is under it there.
        let opened: usize = self.opened_over.iter().filter(|under| under.is_some()).count();
        for i in 0..self.window.back_stack.len() + opened {
            let id: PageId = match self.window.back_stack.get(i) {
                Some(id) => *id,
                None => self.opened_over.iter().enumerate().filter(|(_, under)| under.is_some()).nth(i - self.window.back_stack.len()).map(|(index, _)| PageId::from_index(index)).expect("counted above"),
            };
            if is_set(&self.is_asleep, id) {
                continue;
            }
            let page: &PageUi = self.stack.get(id);
            let is_still: bool = page.kept.is_laid_out() && page.pose.is_none() && !page.runtime.is_moving();
            if self.is_kind_checked[id.index()] || !is_still {
                continue;
            }
            self.is_kind_checked[id.index()] = true;
            let Some(kind) = self.objects[id.index()].as_ref().map(|object| object.kind(page)) else { continue };
            let has_surface_over_window: bool = page.has_surface_over_viewport();
            let root = &page.page.nodes[0];
            let name: &str = if root.name == gogo_ui::NO_STR { "(no name)" } else { page.page.str(root.name) };
            let is_on_backdrop: bool = page.page.has_backdrop;
            if is_on_backdrop && self.window.backdrop.is_none() {
                panic!("page `{name}` says `backdrop` in its file, but the program has no backdrop page: nothing is drawn under it. Call `host.nav.set_backdrop(..)` in the first page's `loaded`, or `Program::set_backdrop(..)` before the first frame");
            }
            if is_on_backdrop && kind == PageKind::Overlay {
                panic!("page `{name}` says `backdrop` in its file and `PageKind::Overlay` in its code: an overlay shows the page under it, a page on the backdrop shows the backdrop page and no page between. Take `const KIND` out of the page");
            }
            if is_on_backdrop && page.covers_viewport() {
                eprintln!("page `{name}` says `backdrop` in its file, but its root covers the window with an opaque background: the backdrop page is drawn and never seen. Take the `backdrop` line out of the file");
            }
            // What is under first page, and under page on the backdrop,
            // is no page of the back stack: nothing to compare.
            if i == 0 || is_on_backdrop {
                continue;
            }
            match (kind, page.covers_viewport()) {
                (PageKind::Fullscreen, false) if !has_surface_over_window => panic!("page `{name}` is `PageKind::Fullscreen`, but its root does not cover the window with an opaque `background=`: the page under it is not drawn, so a hole shows. Give the root an opaque background, or write `const KIND: PageKind = PageKind::Overlay;` in the page. A page whose own code draws all of it has a `Surface` that covers the window"),
                (PageKind::Overlay, true) => eprintln!("page `{name}` is `PageKind::Overlay`, but its root covers the window with an opaque background: the page under it is drawn and never seen. Take `const KIND` out of the page"),
                _ => {}
            }
        }
    }
}

/// How long one piece of warming uploads decoded pictures and shapes
/// texts (`Program::warm_piece`).
///
/// Needed so a touch that comes during a piece waits this long at most,
/// plus one picture's upload and one text (the user's ruling of
/// 2026-12-07).
#[cfg(feature = "gpu")]
const WARM_PIECE_TIME: Duration = Duration::from_millis(2);

/// How far warming of one page got (`Program::warm_piece`).
#[cfg(feature = "gpu")]
#[derive(Clone, Copy, Default)]
struct PageWarming {
    /// Page's layout the fields below are for (`PageUi::layouts`). 0:
    /// page was never warmed.
    layout: u32,
    /// Command its texts are shaped up to: an index into page's draw
    /// list, then into the list of its node drawn above its child
    /// pages.
    text_next: usize,
    is_text_shaped: bool,
    are_pictures_loaded: bool,
    /// Pieces that worked on page since that layout, for the log.
    pieces: u32,
}

/// True when page `id` is drawn this frame: it is in the draw order,
/// and a child page's box is drawn in its parent page, up to a page
/// that is no child page.
#[cfg(feature = "gpu")]
fn is_page_drawn(stack: &PageStack, parent_of: &[Option<(PageId, NodeId)>], id: PageId) -> bool {
    let mut page: PageId = id;
    loop {
        match parent_of[page.index()] {
            None => return stack.order.contains(&page),
            Some((_, NO_NODE)) => return false,
            Some((parent, node)) => {
                let parent_ui: &PageUi = stack.get(parent);
                if parent_ui.runtime.draw_run(&parent_ui.page, node).is_none() {
                    return false;
                }
                page = parent;
            }
        }
    }
}

/// True for a live page marked `Page::HINT_PRELOAD` that is not
/// drawn this frame: `Program::warm_piece` loads its pictures.
///
/// A page that is not marked costs one call here a frame.
#[cfg(feature = "gpu")]
fn is_left_to_warming<A>(objects: &[Option<Box<dyn PageObject<A>>>], stack: &PageStack, parent_of: &[Option<(PageId, NodeId)>], id: PageId) -> bool {
    objects[id.index()].as_ref().is_some_and(|object| object.hints_preload()) && !is_page_drawn(stack, parent_of, id)
}

#[cfg(feature = "gpu")]
impl<A> Program<A> {
    /// Hands `f` the draw commands of page `id` with those of its child
    /// pages, each child page's at the place of its box in the list: after
    /// the box's own commands and those of what the box holds, before
    /// what the file writes after the box. Child pages of one place come
    /// in the order they were set.
    ///
    /// Needed so the file's order says what is on top: a toolbar written
    /// after a dialog's box is drawn over the dialog. Drawn after its
    /// whole parent, a child page covered the toolbar where they overlap.
    ///
    /// A child page whose box is not drawn (gone, hidden, or under such
    /// a box) is not drawn, and neither is one that waits to enter.
    /// Allocates nothing.
    fn list_page_with_children<'a>(&'a self, id: PageId, f: &mut dyn FnMut(&[Draw], &'a gogo_ui::Page)) {
        self.list_page_and_children(id, false, None, f);
    }

    /// `list_page_with_children`. `is_for_strips_picture`: the page's
    /// own commands and its child pages even while a slot shows the
    /// page as strips: what the strips' picture is made of.
    ///
    /// `uncut`: a page whose box, and the boxes around that one, cut
    /// nothing: the page a window of its pane window shows
    /// (`pane_windows`), whose boxes lie beside every box it is in.
    fn list_page_and_children<'a>(&'a self, id: PageId, is_for_strips_picture: bool, uncut: Option<PageId>, f: &mut dyn FnMut(&[Draw], &'a gogo_ui::Page)) {
        let page: &'a PageUi = self.stack.get(id);
        let cut: Option<RectEpx> = self.box_cut_under(id, uncut);
        // A slot shows the page as strips of its picture: they are drawn
        // in its place. Its child pages are in that picture.
        if page.is_drawn_as_strips && !is_for_strips_picture {
            self.list_draws(page, &page.strip_draws, cut, f);
            return;
        }
        let mut listed_to: usize = 0;
        // Where the child page listed last sits: end of its box's
        // commands, then its place in `child_order`.
        let mut last: Option<(usize, usize)> = None;
        loop {
            let next: Option<((usize, usize), PageId)> = self
                .child_order
                .iter()
                .enumerate()
                .filter_map(|(set_at, child)| {
                    let (parent, node): (PageId, NodeId) = self.parent_of[child.index()]?;
                    // A page that waits for the exit of the one it opens
                    // over shows once it starts: drawn before, it stood
                    // in place over the page that turns away.
                    if parent != id || node == NO_NODE || is_set(&self.is_asleep, *child) || (!self.windows.pages_behind.is_empty() && self.windows.pages_behind.contains(child)) || self.window.waiting_to_enter.iter().any(|waiting| waiting.page == *child) {
                        return None;
                    }
                    let box_end: usize = page.runtime.draw_run(&page.page, node)?.end.min(page.draws.len());
                    Some(((box_end, set_at), *child))
                })
                .filter(|(place, _)| last.is_none_or(|last| *place > last))
                .min_by_key(|(place, _)| *place);
            let Some((place, child)) = next else { break };
            self.list_draws(page, &page.draws[listed_to..place.0], cut, f);
            listed_to = place.0;
            self.list_page_and_children(child, false, uncut, f);
            last = Some(place);
        }
        self.list_draws(page, &page.draws[listed_to..], cut, f);
        // The mark of a tab that is dragged, over the child pages too: a
        // pane is often one.
        if let Some(mark) = page.runtime.drop_mark(&page.page) {
            f(&[page.shown_draw(&mark)], &page.page);
        }
        let mut marks = self.posed.borrow_mut();
        marks.clear();
        page.push_marks(&mut marks);
        if !marks.is_empty() {
            f(&marks, &page.page);
        }
    }

    /// Where the boxes around child page `id` cut what it draws, in the
    /// window's epx: each box that says `clip_contents=true`, from its
    /// own up, cuts at its sides. `None`: no box around it cuts, or it
    /// is no child page.
    ///
    /// Needed because a child page fills its box and no more, until a
    /// `page_transition` turns it in 3D: a box that turns is drawn past
    /// the sides of its page, over the bar beside the box. The window
    /// cuts a page that covers it; a box cuts only when its file says so,
    /// because a menu of its page may hang over the box's side.
    fn box_cut_of(&self, id: PageId) -> Option<RectEpx> {
        self.box_cut_under(id, None)
    }

    /// `box_cut_of`, with no cut by the box of the page `uncut` and the
    /// boxes around it (`list_page_and_children`).
    fn box_cut_under(&self, id: PageId, uncut: Option<PageId>) -> Option<RectEpx> {
        if uncut == Some(id) {
            return None;
        }
        let (parent, node): (PageId, NodeId) = self.parent_of.get(id.index()).copied().flatten()?;
        // Kept off screen: in no box.
        if node == NO_NODE {
            return None;
        }
        let around: Option<RectEpx> = self.box_cut_under(parent, uncut);
        let box_page: &PageUi = self.stack.get(parent);
        let is_cut: bool = box_page.runtime.resolved().get(&box_page.page, node, prop::CLIP_CONTENTS).unwrap_or(false);
        // The box's rectangle is what the page lays out in. A page
        // drawn smaller in its box is cut by its own screen.
        let own: Option<RectEpx> = self.stack.get(id).viewport.filter(|_| is_cut);
        match (around, own) {
            (Some(around), Some(own)) => Some(around.intersect(&own)),
            (around, own) => around.or(own),
        }
    }

    /// Hands `f` commands `draws` of `page`, moved and faded as page's
    /// pose says, and cut at `cut` (`box_cut_of`).
    fn list_draws<'a>(&'a self, page: &'a PageUi, draws: &[Draw], cut: Option<RectEpx>, f: &mut dyn FnMut(&[Draw], &'a gogo_ui::Page)) {
        if draws.is_empty() {
            return;
        }
        if page.pose.is_none() && page.fit.is_none() && cut.is_none() {
            f(draws, &page.page);
            return;
        }
        let mut posed = self.posed.borrow_mut();
        posed.clear();
        // A child page in a box that turns: around all of its list, the
        // clips too, so the page is cut at its box as the box is seen.
        let turn: Option<(Draw, Draw)> = page.pose.and_then(|pose| pose.turn).map(crate::pages::PageTurn::push_and_pop);
        posed.extend(turn.map(|(push, _)| push));
        // A page laid out at a size of its own shows only what is on its
        // screen, as on a device. Each part of its list is clipped by
        // itself: the CPU's first frame ends a clip with the list it
        // starts in.
        posed.extend(cut.map(Draw::ClipPush));
        posed.extend(page.screen.map(Draw::ClipPush));
        posed.extend(draws.iter().map(|draw| page.shown_draw(draw)));
        if page.screen.is_some() {
            posed.push(Draw::ClipPop);
        }
        if cut.is_some() {
            posed.push(Draw::ClipPop);
        }
        posed.extend(turn.map(|(_, pop)| pop));
        f(posed.as_slice(), &page.page);
    }
}

#[cfg(feature = "gpu")]
impl<A> Program<A> {
    /// The lists of draw commands the renderer gets this frame, bottom
    /// first, as a new list, for a test.
    ///
    /// Needed by a check of what is drawn that runs on a machine with no
    /// GPU: a page's own list says what the page asks for, not what
    /// reaches the screen.
    pub fn lists_for_renderer(&self) -> Vec<Vec<Draw>> {
        let mut lists: Vec<Vec<Draw>> = Vec::new();
        gogo_wgpu::DrawLists::for_each_list(self, &mut |draws, _| lists.push(draws.to_vec()));
        lists
    }
}

/// Pages as renderer draws them: bottom first, each moved and faded as
/// page's root's anim says, a child page moved and faded with its box
/// and drawn at that box's place in its parent page's list
/// (`list_page_with_children`). A page's Surfaces move and fade with it:
/// their marks are commands of the page's list. Then what each page
/// draws above every page (`PageUi::top_draws`): a shared item that is
/// held or flies, the node a page named `above_children`.
#[cfg(feature = "gpu")]
impl<A> gogo_wgpu::DrawLists for Program<A> {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a gogo_ui::Page)) {
        for id in &self.stack.order {
            // A child page is listed with its parent page.
            if self.parent_of[id.index()].is_none() {
                self.list_page_with_children(*id, f);
            }
        }
        // After every page: left out here, an item that flies from one
        // page to the next showed on neither while it flew.
        for id in &self.stack.order {
            let page: &'a PageUi = self.stack.get(*id);
            if !page.top_draws.is_empty() {
                self.list_draws(page, &page.top_draws, self.box_cut_of(*id), f);
            }
        }
        self.list_drag_label(self.facts.window_in_turn, self.facts.window.screen.view_epx, f);
    }
}
