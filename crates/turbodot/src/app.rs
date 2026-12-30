//! What a program's own state hears from the engine (`App`), and what
//! each of those calls gets (`AppHost`).
//!
//! Needed for work that is the whole program's and no page's: state
//! made once the GPU is there, saved when program goes to background, a
//! model stepped every frame whichever page shows.

use std::any::TypeId;

use crate::device_facts::DeviceRef;
use crate::language::Language;
#[cfg(not(feature = "live"))]
use crate::page::call_as;
use crate::page::{Fonts, Host, Nav, OtherLivePages, PageObject, call_live_page};
use crate::pages::PageId;
use crate::platform::{PlatformAsk, PlatformAsks, SharedImage};
use crate::files::FilesAsks;
use crate::new_version::Updates;
use crate::sound::Sound;
use crate::Waker;

/// Calls a program's state gets from the engine. State that needs none
/// writes `impl turbodot::App for AppState {}`.
///
/// Needed so state hears what happens to the whole program with no
/// page in between, and hears it the same way in a window and with
/// none (`Program::paused`, as a test calls it).
///
/// Functions take no `self`: state is `host.app`, as a page reaches
/// it. A call here reaches pages too (`AppHost::with_page`), and each
/// page reaches state from there.
///
/// Every live page hears `screen_changed`, `paused`, `resumed`,
/// `quitting`, `focus_lost` and `memory_low` too (`Page::paused`, …).
/// When something came back or changed (`screen_changed`, `resumed`,
/// `memory_low`): state first, then pages. When user left (`paused`,
/// `quitting`, `focus_lost`): pages first, then state. State saves
/// there, and by then each page has ended what a finger was doing on
/// it.
pub trait App: Sized + 'static {
    /// GPU that pages are drawn with is there. Called once, before
    /// GPU's first frame, and before pages come back after OS ended
    /// program (`Restorable`).
    ///
    /// WARNING: on Windows, with `DrawWith::CpuThenGpuOnWindows`, state
    /// and pages have frames before this call, drawn by CPU while GPU
    /// starts. With `DrawWith::Gpu` they have none.
    ///
    /// Needed for state that lives on the GPU: a painting's texture, a
    /// game's world. State keeps clones of `gpu.device` and
    /// `gpu.queue`: both are handles.
    #[cfg(feature = "gpu")]
    fn gpu_ready(host: &mut AppHost<'_, Self>, gpu: &crate::Gpu) {
        let _ = (host, gpu);
    }

    /// Called once a frame, before every page's `frame`. `dt_sec`:
    /// seconds since last frame.
    ///
    /// Needed for what runs whichever page shows: a model that takes
    /// answers of another thread, a timer.
    ///
    /// State that needs the next frame too says so in `needs_frames`.
    fn frame(host: &mut AppHost<'_, Self>, dt_sec: f32) {
        let _ = (host, dt_sec);
    }

    /// Asked at a frame's end, after every page's `frame`, once nothing
    /// else keeps frames coming: does state need more frames with nobody
    /// touching the screen? A program whose state and pages all answer
    /// false, with nothing moving, draws no frame until next touch.
    ///
    /// Needed apart from `frame` because pages run after state's
    /// `frame`: work a page starts for state in its own `frame` or
    /// `handle` (a timer, a job on another thread) would be missed by an
    /// answer given there, and its result would show only at next touch.
    ///
    /// WARNING: may be called every frame. Reads state, does no work.
    ///
    /// Returns true to keep frames coming.
    fn needs_frames(host: &AppHost<'_, Self>) -> bool {
        let _ = host;
        false
    }

    /// Screen changed: window's size, device turned, pixels per epx,
    /// screen's safe edges. Called before pages are laid out against
    /// new screen.
    fn screen_changed(host: &mut AppHost<'_, Self>) {
        let _ = host;
    }

    /// Program goes to background (a phone). Called after every live
    /// page's `Page::paused`: what a page ended or handed to state
    /// there is in state now.
    ///
    /// Needed to save what user would lose: OS may end program after
    /// this call, with no other.
    fn paused(host: &mut AppHost<'_, Self>) {
        let _ = host;
    }

    /// Program is in front again, after `paused`.
    fn resumed(host: &mut AppHost<'_, Self>) {
        let _ = host;
    }

    /// Window is closing (a PC): last call state gets, after every
    /// live page's `Page::quitting`.
    fn quitting(host: &mut AppHost<'_, Self>) {
        let _ = host;
    }

    /// Window lost keyboard's focus (a PC). Called after every live
    /// page's `Page::focus_lost`, as `paused` is: a save made here
    /// holds what a page ended there.
    fn focus_lost(host: &mut AppHost<'_, Self>) {
        let _ = host;
    }

    /// OS says memory is short while program is in front: state frees
    /// what it can make again.
    ///
    /// Cached pages are freed by engine, once state and every page
    /// heard this.
    fn memory_low(host: &mut AppHost<'_, Self>) {
        let _ = host;
    }

    /// Another app shared `image` into this one ("share", "open
    /// with"): at start, or while program was in background.
    ///
    /// Needed on state: no page asked for that photo.
    fn image_shared_in(host: &mut AppHost<'_, Self>, image: SharedImage) {
        let _ = (host, image);
    }

    /// One short piece of work for when nothing moves and user does
    /// nothing. A loop that waits for the user (a phone's and a PC's)
    /// calls it, a piece every few ms until it returns false, and
    /// stops at an input. Engine's own pieces come first: pages marked
    /// `Page::HINT_PRELOAD` are warmed.
    ///
    /// Needed for work that would make a stroke stutter: an undo
    /// history to compress.
    ///
    /// WARNING: one call must take a few ms at most. A touch waits
    /// until it returns.
    ///
    /// Returns true while more work is left.
    fn idle_work(host: &mut AppHost<'_, Self>) -> bool {
        let _ = host;
        false
    }
}

/// Program with no state: every call does nothing.
impl App for () {}

/// What a program's state gets with every call (`App`).
///
/// Needed as one value, as a page's `Host` is: state's functions take
/// one parameter, and reach from it what a page reaches, but for a
/// page's own nodes.
pub struct AppHost<'a, A = ()> {
    /// Program-wide state.
    pub app: &'a mut A,
    /// Opens a page, asks for back, adds a layer, sets backdrop page.
    ///
    /// WARNING: what is for a page's own function stops program here
    /// (`Nav::set_child_page`, `remove_child_page`, `keep_off_screen`):
    /// no page is running.
    pub nav: &'a mut Nav<A>,
    /// Program's fonts: adds one no page's file names.
    pub fonts: Fonts<'a>,
    /// Asks of the device that have no answer: share a picture, open a
    /// link, hold screen's rotation.
    pub platform: AppPlatform<'a>,
    /// Plays music, and stops it.
    pub sound: Sound<'a>,
    /// What the pages asked of the disk, for a call into one.
    pub(crate) files: &'a mut FilesAsks,
    /// The new version of the program that waits, as a page's
    /// `Host::updates`.
    pub updates: Updates<'a>,
    /// Loads a load group of pictures, and frees it. No page hears
    /// `Page::group_loaded` of a group state asks for: state reads
    /// `group_progress`.
    pub assets: crate::load_groups::Assets<'a>,
    /// Facts of the device: today's date, its language, its memory.
    /// Program's screen and clock are read through it too (`screen`,
    /// `safe`, `now_secs`, `last_input_secs`, `rest_secs`).
    pub device: DeviceRef<'a>,
    /// Program's language: switches every page to another, says which
    /// one shows.
    pub language: Language<'a>,
    /// Every live page, for a call into one (`with_page`).
    pub(crate) others: OtherLivePages<'a, A>,
}

impl<'a, A: 'static> AppHost<'a, A> {
    /// What a thread of the program's own wakes the window with, once it has
    /// something to show (`Waker`).
    pub fn waker(&self) -> Waker {
        self.device.facts.waker.clone()
    }

    /// Calls `call` now with the live page whose struct is a `P`, as
    /// `Host::with_page`. Allocates nothing.
    ///
    /// Returns false when `call` did not run: no such page is alive.
    pub fn with_page<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.others.page_of_type(TypeId::of::<P>()) else { return false };
        self.call_page(id, call)
    }

    /// Calls `call` now with every live page whose struct is a `P`, in any
    /// window, shown or not, as `Host::with_every_page`.
    ///
    /// Needed where state hands on what one page noted for another of
    /// several pages of one type, such as each open project's: `with_page`
    /// reaches one of them.
    ///
    /// Returns how many it called.
    pub fn with_every_page<P: 'static>(&mut self, mut call: impl FnMut(&mut P, &mut Host<'_, A>)) -> usize {
        let mut called: usize = 0;
        for index in 0..self.others.objects.len() {
            if self.others.is_of_type(index, TypeId::of::<P>()) && self.call_page(PageId::from_index(index), &mut call) {
                called += 1;
            }
        }
        called
    }

    /// Calls `call` now with program's backdrop page, when its struct
    /// is a `P`, as `Host::with_backdrop`. Allocates nothing.
    ///
    /// Returns false when `call` did not run: program has no backdrop
    /// page, or one that is not a `P`.
    pub fn with_backdrop<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.others.backdrop else { return false };
        self.call_page(id, call)
    }

    fn call_page<P: 'static>(&mut self, id: PageId, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        #[cfg(feature = "live")]
        return crate::live::call_page_from_app(self, id, call);
        #[cfg(not(feature = "live"))]
        self.call_object(id, call_as(call))
    }

    /// `call_page` for a page whose type `call` finds out itself. `call`
    /// returns whether it is the one it is for.
    pub(crate) fn call_object(&mut self, id: PageId, call: impl FnOnce(&mut dyn PageObject<A>, &mut Host<'_, A>) -> bool) -> bool {
        call_live_page(&mut *self.app, &mut *self.nav, &mut self.fonts, &mut *self.platform.asks, &mut *self.sound.asks, &mut *self.files, &mut *self.updates.state, &mut self.assets, self.device, &mut self.language, &mut self.others, id, None, call)
    }
}

/// What a program's state asks of the device: `host.platform` of an
/// `AppHost`. Only asks with no answer.
///
/// Needed apart from a page's `Platform`: a photo and a save's answer
/// go to the page that asked (`Page::image_picked`), and state is no
/// page.
pub struct AppPlatform<'a> {
    pub(crate) asks: &'a mut PlatformAsks,
}

impl AppPlatform<'_> {
    /// As `Platform::share_image`.
    pub fn share_image(&mut self, path: &str, subject: &str, body: &str) {
        self.asks.ask(PlatformAsk::ShareImage { path: path.to_string(), subject: subject.to_string(), body: body.to_string() });
    }

    /// As `Platform::mail_log`.
    pub fn mail_log(&mut self, to: &str, subject: &str, body: &str) {
        self.asks.ask(PlatformAsk::MailLog { to: to.to_string(), subject: subject.to_string(), body: body.to_string() });
    }

    /// As `Platform::open_url`.
    pub fn open_url(&mut self, url: &str) {
        self.asks.ask(PlatformAsk::OpenUrl { url: url.to_string() });
    }

    /// As `Platform::announce`.
    pub fn announce(&mut self, words: &str) {
        self.asks.ask(PlatformAsk::Announce { words: words.to_string() });
    }

    /// As `Platform::copy_text`.
    pub fn copy_text(&mut self, text: &str) {
        self.asks.ask(PlatformAsk::CopyText { text: text.to_string() });
    }

    /// As `Platform::open_store_page`.
    pub fn open_store_page(&mut self, app_id: &str) {
        self.asks.ask(PlatformAsk::OpenStorePage { app_id: app_id.to_string() });
    }

    /// As `Platform::move_to_background`.
    pub fn move_to_background(&mut self) {
        self.asks.ask(PlatformAsk::MoveToBackground);
    }

    /// As `Platform::lock_orientation`.
    pub fn lock_orientation(&mut self, is_locked: bool) {
        self.asks.ask(PlatformAsk::LockOrientation { is_locked });
    }

    /// As `Platform::set_rotation_crossfade`.
    pub fn set_rotation_crossfade(&mut self, is_on: bool) {
        self.asks.ask(PlatformAsk::SetRotationCrossfade { is_on });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_state_gets_is_the_same_bytes_for_each_state() {
        crate::same_layout::assert_same_layout!(AppHost<A>, AppHost<'static, A>, { app, nav, fonts, platform, sound, files, updates, assets, device, language, others });
    }
}
