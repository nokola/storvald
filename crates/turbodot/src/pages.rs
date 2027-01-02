//! Several gogo pages in one window: laid out, drawn and touched in one
//! order.
//!
//! - [`UiAssets`] is what every page of an app shares: the text engine,
//!   the pictures and the language.
//! - [`PageUi`] is one page with its state, its input and its last
//!   frame.
//! - [`PageStack`] holds the pages of one window. It draws them bottom
//!   first, and gives a touch to the topmost page that takes it.
//! - [`PagePlatform`] is what a page reads from the screen: the safe
//!   insets, the orientation and size class, the language.
//!
//! Needed because a page is more than its `Page`: its state, its input and
//! its last layout belong together, and "which page takes this finger"
//! needs all of them, in draw order.
//!
//! Nothing here needs a window or a GPU. The calls that write a picture to
//! the GPU or draw a page to a texture need the cargo feature `gpu`.


#[cfg(feature = "live")]
mod live_change;

use std::cell::RefCell;
use std::sync::Arc;

use gogo_text::{EpxMeasure, TextEngine};
use gogo_ui::outlines::{MotionEnd, Outlines};
use gogo_ui::page::StaticPage;
use gogo_ui::reload::{Refused, Reloader};
use gogo_ui::{ArrangementId, Buttons, Color_Straight_Srgb_4xU8_RGBA, Draw, Event, EventList, ImageKey, Images, Input, KeptFrame, Key, Kind, Locale, MOUSE_ID, Mods, NodeId, NodeName, Orientation, Page, Phase, PropKey, RectEpx, Resolved, Runtime, ScreenClass, Touch, Value, boxes_at, hit, input_boxes, resolve, shows_itself};
use gogo_ui::{EdgesEpx, Epx, EpxPerDp, PointEpx, Px, PxPerEpx, WholeSizePx};
use gogo_ui::{SizeEpx, SizePx, SizeStory};

/// A picture file's bytes: written into the program by its build, or read
/// while it runs, for a page it was not built with (`PageWithFiles`).
///
/// Needed so a picture read while the program runs decodes on the decode
/// thread, is freed and decodes again, as a built one does. A copy is one
/// count more of the bytes, never the bytes again.
#[derive(Clone, Debug)]
pub enum PictureFile {
    Built(&'static [u8]),
    Read(Arc<[u8]>),
}

impl std::ops::Deref for PictureFile {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            PictureFile::Built(bytes) => bytes,
            PictureFile::Read(bytes) => bytes,
        }
    }
}

impl PartialEq for PictureFile {
    fn eq(&self, other: &PictureFile) -> bool {
        **self == **other
    }
}

/// Every picture an app's pages name or its code shows, with what the host
/// keeps about each: its size, whether it loads late, and the file bytes
/// still to decode.
///
/// Needed because a picture's size is an input of layout (`aspect=natural`
/// works one side out from the other), so every key a page can name needs
/// a size row. With the columns in separate lists, a key that code made
/// while the app ran had no size row, and its Image was laid out 0 wide:
/// the user saw an empty place where a thumbnail belonged. Here `intern`
/// grows every column, and `upload_image` writes the pixels and the size
/// together.
pub struct ImageTable {
    keys: Images,
    /// (width, height) in pixels: read from the file's header when the app
    /// starts, so `aspect=natural` lays out before the decode, or written
    /// by `upload_image` for a picture that code shows. `None` = not known
    /// yet.
    sizes: Vec<Option<WholeSizePx>>,
    /// Whether every line that names the picture says `loading=lazy`.
    is_lazy: Vec<bool>,
    /// The file bytes still to decode. `None` = uploaded, or a picture of
    /// the app's code, which has no file.
    pending: Vec<Option<PictureFile>>,
    /// How many of `pending` are still `Some`.
    pending_count: usize,
    /// The file bytes, kept after the upload: a picture `release_unmarked`
    /// freed decodes from them again when a page shows it the next time.
    files: Vec<Option<PictureFile>>,
    /// Whether a page marked the picture `release=unused`. Only these may
    /// `release_unmarked` free.
    can_release: Vec<bool>,
    /// The first key that is not for a picture of the build: a build made while
    /// the program runs may have more of them (`leave_room`).
    #[cfg(feature = "live")]
    built_until: usize,
    /// The load groups `assets.toml` names, and each picture's group.
    pub(crate) groups: crate::load_groups::Groups,
}

impl ImageTable {
    /// The table of an app at its start: the keys its build made, with one
    /// row per key in each of the three columns.
    ///
    /// WARNING: panics when a column is not as long as `keys`.
    pub fn new(keys: Images, pending: Vec<Option<PictureFile>>, is_lazy: Vec<bool>, sizes: Vec<Option<WholeSizePx>>) -> ImageTable {
        assert!(pending.len() == keys.len() && is_lazy.len() == keys.len() && sizes.len() == keys.len(), "one row per key: {} keys, {} pending, {} lazy, {} sizes", keys.len(), pending.len(), is_lazy.len(), sizes.len());
        let files: Vec<Option<PictureFile>> = pending.clone();
        // Outlines are never decoded: the text engine draws them.
        let mut pending = pending;
        for file in &mut pending {
            if file.as_ref().is_some_and(|bytes| Outlines::is_outlines(bytes)) {
                *file = None;
            }
        }
        let pending_count: usize = pending.iter().filter(|bytes| bytes.is_some()).count();
        let can_release: Vec<bool> = vec![false; files.len()];
        ImageTable {
            #[cfg(feature = "live")]
            built_until: keys.len(),
            keys,
            sizes,
            is_lazy,
            pending,
            pending_count,
            files,
            can_release,
            groups: Default::default(),
        }
    }

    /// Takes what a build's `assets.toml` files say of when pictures load
    /// (`Built::loads`): a `lazy` one loads late at its first show, as
    /// `loading=lazy`, and a group's picture loads with its group.
    ///
    /// Needed apart from `new`: a table made for a test, or by a host
    /// with no `Built`, has no load settings.
    pub fn set_loads(&mut self, loads: &crate::load_groups::PictureLoads) {
        self.groups = crate::load_groups::Groups::new(&self.keys, loads, &mut self.is_lazy);
    }

    /// A table of the keys alone, for a test or a page on its own: no bytes
    /// to decode, nothing that loads late, no size before an upload.
    pub fn from_keys(keys: Images) -> ImageTable {
        let count: usize = keys.len();
        ImageTable::new(keys, vec![None; count], vec![false; count], vec![None; count])
    }

    /// The key of the picture named `name`, made now if the name is new.
    /// Every column gets its row here, so a key never points past the
    /// table.
    pub fn intern(&mut self, name: &str) -> ImageKey {
        let key: ImageKey = self.keys.intern(name);
        if key.index() >= self.sizes.len() {
            self.sizes.push(None);
            self.is_lazy.push(false);
            self.pending.push(None);
            self.files.push(None);
            self.can_release.push(false);
        }
        key
    }

    /// The key of the picture file `name` read while the program runs,
    /// with `bytes` to decode: a page the program was not built with names
    /// it (`PageWithFiles`). It decodes on the decode thread, as a
    /// `loading=lazy` picture does, and its pixels leave the GPU when no
    /// page shows it, as `release=unused` says.
    ///
    /// Gotcha: a name has one file for as long as the program runs, so a
    /// file that changed on the disk needs another name. `PageWithFiles`
    /// names each by its path and what it holds.
    pub fn add_file(&mut self, name: &str, bytes: Arc<[u8]>) -> ImageKey {
        if let Some(key) = self.keys.get(name) {
            return key;
        }
        let key: ImageKey = self.intern(name);
        let at: usize = key.index();
        self.sizes[at] = crate::pictures::picture_size(&bytes);
        self.is_lazy[at] = true;
        self.can_release[at] = true;
        let is_outlines: bool = Outlines::is_outlines(&bytes);
        let file: PictureFile = PictureFile::Read(bytes);
        self.files[at] = Some(file.clone());
        // Outlines are never decoded: the text engine draws them.
        if !is_outlines {
            self.pending[at] = Some(file);
            self.pending_count += 1;
        }
        key
    }

    /// Every picture made of outlines, with its bytes: what the text
    /// engine draws (`TextEngine::set_outlines`).
    pub fn outlines(&self) -> impl Iterator<Item = (ImageKey, &PictureFile)> {
        self.files.iter().enumerate().filter_map(|(i, file)| file.as_ref().filter(|bytes| Outlines::is_outlines(bytes)).map(|file| (ImageKey::new(i as u32), file)))
    }

    /// Writes the size of a picture whose pixels come later, for layout.
    ///
    /// Needed for a picture code makes: the page lays out at its size in
    /// the frame it was made, before a GPU frame uploads it, and with no
    /// GPU at all.
    ///
    /// WARNING: panics for a key that is not of this table.
    ///
    /// Returns true when the size changed: page that shows it is laid
    /// out again.
    pub fn set_size(&mut self, key: ImageKey, size: WholeSizePx) -> bool {
        let row: &mut Option<WholeSizePx> = &mut self.sizes[key.index()];
        let has_changed: bool = *row != Some(size);
        *row = Some(size);
        has_changed
    }

    /// The key `name` already has. Never makes one.
    pub fn get(&self, name: &str) -> Option<ImageKey> {
        self.keys.get(name)
    }

    pub fn name(&self, key: ImageKey) -> &str {
        self.keys.name(key)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.len() == 0
    }

    /// (width, height) in pixels of the picture; `None` until it is known.
    pub fn size(&self, key: ImageKey) -> Option<WholeSizePx> {
        self.sizes.get(key.index()).copied().flatten()
    }

    /// The sizes by key: what layout measures `aspect=natural` against
    /// (`EpxMeasure::images`).
    pub fn sizes(&self) -> &[Option<WholeSizePx>] {
        &self.sizes
    }

    /// Whether the picture loads late, on a thread, at its first show:
    /// every Image line that names it says `loading=lazy`, or its
    /// `assets.toml` says `loading = "lazy"`.
    pub fn is_lazy(&self, key: ImageKey) -> bool {
        self.is_lazy.get(key.index()).copied().unwrap_or(false)
    }

    /// Whether the picture can show now: its pixels are on the GPU, or it
    /// is made of outlines, which the text engine draws. With no cargo
    /// feature `gpu`, every picture: no frame waits for an upload.
    pub(crate) fn is_ready(&self, key: ImageKey) -> bool {
        !cfg!(feature = "gpu") || self.pending.get(key.index()).is_none_or(|file| file.is_none())
    }

    /// The file bytes the picture still has to decode; `None` once it is
    /// uploaded, and for a picture of the app's code.
    pub fn pending_bytes(&self, key: ImageKey) -> Option<&[u8]> {
        self.pending_file(key).map(|file| &**file)
    }

    /// `pending_bytes`, as a file a decode thread can keep.
    pub fn pending_file(&self, key: ImageKey) -> Option<&PictureFile> {
        self.pending.get(key.index())?.as_ref()
    }

    /// Takes the bytes to decode, for a caller that decodes and uploads
    /// them.
    ///
    /// Returns `None` when nothing is pending for `key`.
    pub fn take_pending(&mut self, key: ImageKey) -> Option<PictureFile> {
        let file: PictureFile = self.pending.get_mut(key.index())?.take()?;
        self.pending_count -= 1;
        Some(file)
    }

    /// How many pictures still have file bytes to decode.
    pub fn pending_count(&self) -> usize {
        self.pending_count
    }

    /// Marks the pictures the pages declared `release=unused`. Only these
    /// may `release_unmarked` free.
    pub fn set_release_unused(&mut self, keys: &[ImageKey]) {
        for key in keys {
            if let Some(can_release) = self.can_release.get_mut(key.index()) {
                *can_release = true;
            }
        }
    }

    /// Whether `release_unmarked` may free the picture: the pages
    /// declared it `release=unused`, or it is of a load group no page asks
    /// for. `key` is a whole picture's, never a slice's
    /// (`Page::picture_of`).
    pub(crate) fn can_release(&self, key: ImageKey) -> bool {
        self.can_release.get(key.index()).copied().unwrap_or(false) || self.groups.is_of_group_not_asked(key)
    }
}

#[cfg(feature = "gpu")]
impl ImageTable {
    /// Marks every picture that has a file as still to decode.
    ///
    /// Needed for a renderer that was made new: it has none of the
    /// pictures the table counts as uploaded, and a page would show an
    /// empty place where each belongs.
    ///
    /// A picture code uploaded has no file: code uploads it again.
    pub fn forget_uploads(&mut self) {
        self.groups.forget_uploads();
        for i in 0..self.files.len() {
            if self.pending[i].is_none() && self.files[i].as_ref().is_some_and(|bytes| !Outlines::is_outlines(bytes)) {
                self.pending[i] = self.files[i].clone();
                self.pending_count += 1;
            }
        }
    }

    /// Frees the GPU copy of every `release=unused` picture that `live`
    /// (by key index) does not mark, and of every picture of a load group
    /// no page asks for. Each decodes again from its file when a page
    /// shows it the next time.
    ///
    /// Needed because a big picture that a page shows now and then would
    /// stay on the GPU for as long as the app runs.
    ///
    /// Every other picture stays: one without `release=unused`, and one
    /// the app's code uploaded, which has no file to decode again.
    ///
    /// Adds the keys it freed to `freed`, so the host lets its decoder
    /// send them again.
    pub fn release_unmarked(&mut self, renderer: &mut gogo_wgpu::UiRenderer, device: &wgpu::Device, live: &[bool], freed: &mut Vec<ImageKey>) {
        for i in 0..self.files.len() {
            let Some(file) = &self.files[i] else { continue };
            let key: ImageKey = ImageKey::new(i as u32);
            if !self.can_release(key) || self.pending[i].is_some() || live.get(i).copied().unwrap_or(false) {
                continue;
            }
            if !renderer.release_image(device, key) {
                continue;
            }
            self.pending[i] = Some(file.clone());
            self.pending_count += 1;
            freed.push(key);
        }
    }

    /// The one way a picture's pixels reach the screen: writes the texture
    /// and records the size for layout, together.
    ///
    /// Needed because a texture whose size layout does not know is drawn
    /// into a box 0 wide: the user sees nothing where the picture belongs.
    ///
    /// WARNING: panics for a key that is not of this table. `intern` it
    /// here first.
    ///
    /// Returns whether the size changed. A host that laid the page out
    /// before this call then marks its runtime dirty, or the Image keeps
    /// its old width.
    pub fn upload_image(&mut self, renderer: &mut gogo_wgpu::UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, key: ImageKey, rgba: &[u8], size: WholeSizePx) -> bool {
        let row: &mut Option<WholeSizePx> = self.sizes.get_mut(key.index()).unwrap_or_else(|| panic!("upload_image: key {} is not in this table ({} keys): intern it here first", key.index(), self.keys.len()));
        let has_changed: bool = *row != Some(size);
        *row = Some(size);
        renderer.write_image_texture_only(device, queue, key, rgba, size);
        has_changed
    }
}

/// Marks in `live`, by key index, every picture `page` can show without
/// code writing it again: each Image's `source=`, every source code wrote,
/// and a picture a `when` shows right now. An atlas slice marks its whole
/// picture.
///
/// A picture that only an inactive `when` names is not marked: freeing it
/// costs one decode when that state shows it.
pub fn mark_page_pictures(page: &Page, runtime: &Runtime, live: &mut [bool]) {
    let mut mark = |value: Value| {
        if let Value::VImage(key) = gogo_ui::runtime::deref(page, runtime.variant, value)
            && let Some(is_live) = live.get_mut(page.picture_of(key).index())
        {
            *is_live = true;
        }
    };
    for (i, node) in page.nodes.iter().enumerate() {
        if node.kind == Kind::Image
            && let Some(value) = page.prop(NodeId::new(i as u32), PropKey::Source)
        {
            mark(value);
        }
    }
    for (_, prop) in &runtime.writes {
        if prop.key == PropKey::Source {
            mark(prop.value);
        }
    }
    for (_, prop) in &runtime.resolved().overrides {
        if prop.key == PropKey::Source {
            mark(prop.value);
        }
    }
}

/// What every page of an app lays out and draws against.
pub struct UiAssets {
    /// Shapes text and keeps the glyphs. In a `RefCell` because layout
    /// measures text through a shared reference.
    pub text: RefCell<TextEngine>,
    /// Every picture the pages name or code shows.
    pub images: ImageTable,
    /// How long the motion of each picture that moves lasts, from the
    /// start of its outlines (`Outlines::motion_end_of`): what every
    /// page's runtime plays an `anim … for=` by.
    picture_motion_ends: Vec<(ImageKey, MotionEnd)>,
    /// What each picture that says so shows, in words (an SVG's
    /// `aria-label`): a page's runtime names its Images by them to a
    /// screen reader. Made again with `picture_motion_ends`, and taken
    /// by a page with it.
    picture_accessibility_names: Vec<(ImageKey, Box<str>)>,
    /// Goes up each time `picture_motion_ends` is made again. A page
    /// that last saw another number takes the list
    /// (`PageUi::picture_motion_ends_seen`). Starts at 1: a page starts
    /// at 0, with no list.
    picture_motion_ends_version: u32,
    /// The pictures texts name by address (Markdown's `![words](address)`):
    /// found for layout, loaded on a thread.
    pub(crate) text_pictures: crate::text_pictures::TextPictures,
    /// The language every page shows: one table, shared by every page's
    /// runtime and handed to the renderer. `None` = the texts as the
    /// files have them.
    pub locale: Option<Arc<Locale>>,
    /// What layouts left a frame to do, as bits: `LAYOUT_RAN` from any
    /// layout, `SURFACE_ASKS` from one that left a page with a `Surface
    /// draw=commands` to write, `MOUSE_CAPTURE_NEWS` from one after which
    /// another Surface of its page asks for the mouse, or none does,
    /// `PICTURE_LET_GO` from one after which a page's code no longer
    /// writes a `release=unused` picture it wrote before.
    ///
    /// Needed here, in what every page lays out against, and as one
    /// number: a frame in which no page is laid out asks no page for
    /// either, and costs one read for both. In a `Cell` because layout
    /// has a shared reference.
    layout_news: std::cell::Cell<u8>,
    /// Program's ad service, which layout asks for a banner's size.
    #[cfg(feature = "ads")]
    pub(crate) ads: crate::ads::Ads,
}

/// How long the motion of each picture of `images` that moves lasts.
///
/// Needed because a page's runtime plays a picture (`anim … for=`) for
/// as long as the picture's file says, and only the first bytes of each
/// file are read for it here, not its shapes.
fn motion_ends(images: &ImageTable) -> Vec<(ImageKey, MotionEnd)> {
    images
        .outlines()
        .filter_map(|(key, file)| Some((key, Outlines::motion_end_of(file).ok()??)))
        .collect()
}

/// What each picture of `images` that says so shows, in words.
///
/// Needed because a page's runtime names an Image to a screen reader by
/// its picture's words, and only the first bytes of each file are read
/// for them here, not its shapes.
fn accessibility_names(images: &ImageTable) -> Vec<(ImageKey, Box<str>)> {
    images
        .outlines()
        .filter_map(|(key, file)| Some((key, Box::from(Outlines::accessibility_name_of(file).ok()??))))
        .collect()
}

/// A picture file's bytes as the text engine keeps outlines: neither is
/// copied.
fn outlines_bytes(file: &PictureFile) -> gogo_text::OutlinesBytes {
    match file {
        PictureFile::Built(bytes) => gogo_text::OutlinesBytes::Built(bytes),
        PictureFile::Read(bytes) => gogo_text::OutlinesBytes::Read(bytes.clone()),
    }
}

/// `UiAssets::layout_news`: a page has a `Surface draw=commands` to write.
pub(crate) const SURFACE_ASKS: u8 = 1;
/// `UiAssets::layout_news`: who asks for the mouse may have changed.
pub(crate) const MOUSE_CAPTURE_NEWS: u8 = 2;
/// `UiAssets::layout_news`: a page was laid out, or a page came into
/// draw order: one may be owed its `Page::after_layout`
/// (`PageUi::is_layout_new`).
pub(crate) const LAYOUT_RAN: u8 = 4;
/// `UiAssets::layout_news`: a page's code no longer writes a
/// `release=unused` picture it wrote at the page's layout before (a sticker
/// sheet that another category's sheet replaced). No page may show it any
/// more, so the program frees what no page shows before its next draw, as
/// after a page is freed.
pub(crate) const PICTURE_LET_GO: u8 = 8;
/// `UiAssets::layout_news`: a pane window of a page's Dock came or went
/// (`gogo_ui::Runtime::take_pane_windows_news`): the program opens or closes
/// the window that shows it.
pub(crate) const PANE_WINDOW_NEWS: u8 = 16;

impl UiAssets {
    pub fn new(text: TextEngine, images: ImageTable) -> UiAssets {
        let mut text: TextEngine = text;
        // Pictures made of outlines are drawn by the text engine, into
        // its color atlas: it reads each one's bytes when a page first
        // draws it.
        for (key, file) in images.outlines() {
            text.set_outlines(key, outlines_bytes(file));
        }
        let picture_motion_ends: Vec<(ImageKey, MotionEnd)> = motion_ends(&images);
        let picture_accessibility_names: Vec<(ImageKey, Box<str>)> = accessibility_names(&images);
        UiAssets {
            text: RefCell::new(text),
            images,
            picture_motion_ends,
            picture_accessibility_names,
            picture_motion_ends_version: 1,
            text_pictures: crate::text_pictures::TextPictures::default(),
            locale: None,
            layout_news: std::cell::Cell::new(0),
            #[cfg(feature = "ads")]
            ads: crate::ads::Ads::new(),
        }
    }

    /// The key of the picture file `name` read while the program runs
    /// (`ImageTable::add_file`), with its pixels to decode or, for
    /// outlines, given to the text engine to draw.
    pub fn add_picture_file(&mut self, name: &str, bytes: Arc<[u8]>) -> ImageKey {
        let is_new: bool = self.images.get(name).is_none();
        let key: ImageKey = self.images.add_file(name, bytes);
        if is_new && let Some((_, file)) = self.images.outlines().find(|(k, _)| *k == key) {
            let bytes: gogo_text::OutlinesBytes = outlines_bytes(file);
            self.text.get_mut().set_outlines(key, bytes);
        }
        if is_new {
            self.note_picture_files_changed();
        }
        key
    }

    /// Reads again how long each picture's motion lasts, after a picture
    /// file came or changed. Every page takes the new list at its next
    /// frame, and the pictures that play start again.
    pub(crate) fn note_picture_files_changed(&mut self) {
        let ends: Vec<(ImageKey, MotionEnd)> = motion_ends(&self.images);
        let names: Vec<(ImageKey, Box<str>)> = accessibility_names(&self.images);
        if ends != self.picture_motion_ends || names != self.picture_accessibility_names {
            self.picture_motion_ends = ends;
            self.picture_accessibility_names = names;
            self.picture_motion_ends_version += 1;
        }
    }

    /// Takes what layouts since the last call left a frame to do:
    /// `LAYOUT_RAN`, `SURFACE_ASKS`, `MOUSE_CAPTURE_NEWS`,
    /// `PICTURE_LET_GO`, or 0 when no page was laid out.
    pub(crate) fn take_layout_news(&self) -> u8 {
        self.layout_news.replace(0)
    }

    /// Says that a page may be owed its `Page::after_layout` for a
    /// reason no layout knows: a page laid out while it was not drawn
    /// came into draw order.
    pub(crate) fn note_layout_ran(&self) {
        self.layout_news.set(self.layout_news.get() | LAYOUT_RAN);
    }

    /// Says that who asks for the mouse may have changed, for a reason
    /// no layout knows: another page is on top, the window lost the
    /// keyboard.
    pub(crate) fn note_mouse_capture_news(&self) {
        self.layout_news.set(self.layout_news.get() | MOUSE_CAPTURE_NEWS);
    }

    /// True when a layout since the last call left a page with a
    /// `Surface draw=commands` to write (`Runtime::next_surface_to_draw`).
    /// A host with pages of its own that have such Surfaces calls it
    /// once a frame, and asks its pages only on true.
    pub fn take_surface_asks(&self) -> bool {
        let news: u8 = self.layout_news.get();
        self.layout_news.set(news & !SURFACE_ASKS);
        news & SURFACE_ASKS != 0
    }

    /// Sets the language: `bcp47` for the text engine (where a line
    /// breaks, which font a script falls back to), and `locale`, the table
    /// a `PageStack` hands its pages.
    pub fn set_locale(&mut self, locale: Option<Arc<Locale>>, bcp47: &str) {
        self.text.borrow_mut().set_locale(bcp47);
        self.locale = locale;
    }

    /// What layout measures text and pictures with, at `px_per_epx`.
    pub fn measure(&self, px_per_epx: PxPerEpx) -> EpxMeasure<'_> {
        EpxMeasure { engine: &self.text, px_per_epx, font: None, images: self.images.sizes() }
    }

    /// What a page of these assets is laid out with: `measure`, the
    /// pictures its texts name by address, and with the cargo feature
    /// `ads` the ad service's banner sizes.
    pub(crate) fn page_measure(&self, px_per_epx: PxPerEpx) -> PageMeasure<'_> {
        PageMeasure {
            text: self.measure(px_per_epx),
            images: &self.images,
            text_pictures: &self.text_pictures,
            #[cfg(feature = "ads")]
            ads: &self.ads,
        }
    }
}

/// `EpxMeasure` that also finds the pictures a page's texts name by
/// address, and answers an `AdBanner` box's size from the program's ad
/// service.
pub(crate) struct PageMeasure<'a> {
    text: EpxMeasure<'a>,
    images: &'a ImageTable,
    text_pictures: &'a crate::text_pictures::TextPictures,
    #[cfg(feature = "ads")]
    ads: &'a crate::ads::Ads,
}

impl gogo_ui::layout::TextMeasure for PageMeasure<'_> {
    #[inline]
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        self.text.measure(text, font_size, max_width, font)
    }

    #[inline]
    fn measure_spaced(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>, letter_spacing: Epx) -> SizeEpx {
        self.text.measure_spaced(text, font_size, max_width, font, letter_spacing)
    }

    #[inline]
    fn narrowest_wrap(&self, text: &str, font_size: Epx, font: Option<&str>) -> Epx {
        self.text.narrowest_wrap(text, font_size, font)
    }

    fn first_baseline(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> Epx {
        self.text.first_baseline(text, font_size, max_width, font)
    }

    fn first_baseline_rich(&self, rich: gogo_ui::RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> Epx {
        self.text.first_baseline_rich(rich, font_size, max_width, font)
    }

    #[inline]
    fn measure_rich(&self, rich: gogo_ui::RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        self.text.measure_rich(rich, font_size, max_width, font)
    }

    #[inline]
    fn narrowest_wrap_rich(&self, rich: gogo_ui::RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        self.text.narrowest_wrap_rich(rich, font_size, font)
    }

    #[inline]
    fn rich_places(&self, shown: gogo_ui::layout::ShownRich<'_>, places: &mut Vec<(gogo_ui::FormatId, RectEpx)>) {
        self.text.rich_places(shown, places);
    }

    fn rich_boxes(&self, shown: gogo_ui::layout::ShownRich<'_>, boxes: &mut Vec<(gogo_ui::NodeId, RectEpx)>) {
        self.text.rich_boxes(shown, boxes);
    }

    fn rich_index_at(&self, shown: gogo_ui::layout::ShownRich<'_>, at: gogo_ui::PointEpx) -> usize {
        self.text.rich_index_at(shown, at)
    }

    fn caret_places(&self, text: &str, font_size: Epx, width: Epx, font: Option<&str>, places: &mut gogo_ui::field::CaretPlaces) {
        self.text.caret_places(text, font_size, width, font, places);
    }

    fn rich_word_at(&self, shown: gogo_ui::layout::ShownRich<'_>, at: gogo_ui::PointEpx) -> std::ops::Range<usize> {
        self.text.rich_word_at(shown, at)
    }

    fn rich_range_rects(&self, shown: gogo_ui::layout::ShownRich<'_>, ranges: &[std::ops::Range<usize>], rects: &mut Vec<RectEpx>) {
        self.text.rich_range_rects(shown, ranges, rects);
    }

    #[inline]
    fn image_size(&self, key: ImageKey) -> Option<SizePx> {
        self.text.image_size(key)
    }

    fn find_picture(&self, address: &str, folder: Option<&std::path::Path>) -> gogo_ui::FoundPicture {
        self.text_pictures.find(address, folder, self.images)
    }

    #[inline]
    fn pictures_serial(&self) -> u64 {
        self.text_pictures.serial()
    }

    #[cfg(feature = "ads")]
    fn ad_banner_size(&self, width: Option<Epx>) -> Option<SizeEpx> {
        self.ads.banner_size(width, self.text.px_per_epx)
    }

    /// Changes too when another ad service answers: its banners may be
    /// another size.
    #[cfg(feature = "ads")]
    #[inline]
    fn identity(&self) -> u64 {
        self.text.identity() ^ self.ads.generation().wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    #[cfg(not(feature = "ads"))]
    #[inline]
    fn identity(&self) -> u64 {
        self.text.identity()
    }
}

/// The three things a page reads from the screen it is on: the safe insets
/// (`padding_top=safe`), the orientation and the size class (`when
/// screen.landscape`), and the language (`text=/key`).
///
/// Needed as one value so a host that hands a page one hands it all three:
/// a page that was given the insets and not the language showed its texts
/// in English inside a translated app.
#[derive(Clone, Debug)]
pub struct PagePlatform {
    /// What the notch and the on-screen keyboard cover at each edge, in
    /// epx: left, top, right, bottom.
    pub safe: EdgesEpx,
    pub orientation: Orientation,
    pub class: ScreenClass,
    /// Epx one density unit is in the view (`Screen::at_least_scale`):
    /// what a dead zone's length follows (`gogo_ui::DeadZone`). 1
    /// until a host says.
    pub epx_per_dp: EpxPerDp,
    /// The language table; `None` = the texts as the files have them.
    pub locale: Option<Arc<Locale>>,
    /// Whether program shows ads now: an `AdBanner` box takes its
    /// banner's room, or none.
    #[cfg(feature = "ads")]
    pub(crate) shows_ads: bool,
}

impl PagePlatform {
    pub fn new(safe: EdgesEpx, orientation: Orientation, class: ScreenClass, locale: Option<Arc<Locale>>) -> PagePlatform {
        PagePlatform {
            safe,
            orientation,
            class,
            epx_per_dp: EpxPerDp::ONE,
            locale,
            #[cfg(feature = "ads")]
            shows_ads: false,
        }
    }

    /// Replaces the insets, the orientation and the size class. The
    /// language stays.
    pub fn set_screen_and_insets(&mut self, safe: EdgesEpx, orientation: Orientation, class: ScreenClass) {
        self.safe = safe;
        self.orientation = orientation;
        self.class = class;
    }

    /// Writes all three into `runtime`, and marks it dirty only when one
    /// of them changed.
    ///
    /// Needed because a host calls this for every page on every frame, and
    /// a runtime marked dirty lays its page out again.
    pub fn apply(&self, page: &Page, runtime: &mut Runtime) {
        if runtime.safe != self.safe {
            runtime.safe = self.safe;
            runtime.dirty = true;
        }
        runtime.set_screen(page, self.orientation, self.class);
        // Moves no box: not a reason to lay out again.
        runtime.epx_per_dp = self.epx_per_dp;
        if !is_same_locale(&runtime.locale, &self.locale) {
            runtime.set_locale(self.locale.clone());
        }
        #[cfg(feature = "ads")]
        runtime.set_shows_ads(self.shows_ads);
    }

    /// The platform for a child page laid out at a size of its own, as on
    /// a device of that size (`PageUi::set_child_page_size`): its screen
    /// is that size's, with no safe area.
    pub fn on_device(&self, size: SizeEpx) -> PagePlatform {
        PagePlatform {
            safe: EdgesEpx::default(),
            orientation: Orientation::from_view(size),
            class: ScreenClass::from_view(size),
            epx_per_dp: self.epx_per_dp,
            locale: self.locale.clone(),
            #[cfg(feature = "ads")]
            shows_ads: self.shows_ads,
        }
    }

    /// This one with the size class `class` in place of its own; `None`
    /// changes nothing (`PageUi::set_child_page_class`).
    pub(crate) fn in_class(self, class: Option<ScreenClass>) -> PagePlatform {
        PagePlatform { class: class.unwrap_or(self.class), ..self }
    }

    /// The platform for a child page laid out at `rect` inside `window`,
    /// both in epx: at each edge, the part of the inset that the distance
    /// from `rect` to the window's edge does not already cover.
    ///
    /// Needed so nothing is inset twice: a child at the window's edge gets
    /// the whole inset, and a child inside a padded parent gets none.
    pub fn residual(&self, window: RectEpx, rect: RectEpx) -> PagePlatform {
        let safe: EdgesEpx = EdgesEpx {
            left: (self.safe.left - (rect.x - window.x)).max(Epx::ZERO),
            top: (self.safe.top - (rect.y - window.y)).max(Epx::ZERO),
            right: (self.safe.right - (window.right() - rect.right())).max(Epx::ZERO),
            bottom: (self.safe.bottom - (window.bottom() - rect.bottom())).max(Epx::ZERO),
        };
        PagePlatform {
            safe,
            orientation: self.orientation,
            class: self.class,
            epx_per_dp: self.epx_per_dp,
            locale: self.locale.clone(),
            #[cfg(feature = "ads")]
            shows_ads: self.shows_ads,
        }
    }
}

/// Every `AdBanner` box of `page`.
#[cfg(feature = "ads")]
fn ad_banners_of(page: &Page) -> Vec<NodeId> {
    page.node_ids().filter(|node| page.nodes[*node].kind == Kind::AdBanner).collect()
}

/// Whether `a` and `b` are the same language table, or both none. A
/// `Locale` cannot be compared, and a table is one shared allocation, so
/// the two are the same when they point at the same one.
pub(crate) fn is_same_locale(a: &Option<Arc<Locale>>, b: &Option<Arc<Locale>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// How a mark shows on a box (`PageUi::set_marks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkLook {
    /// The color of the line around the box, inside its edges.
    pub line: Color_Straight_Srgb_4xU8_RGBA,
    /// How thick that line is as the window shows it, on a page drawn smaller
    /// in its box too (`PageFit`).
    pub thickness: Epx,
    /// The color over the whole box: a see-through one, so the box shows.
    /// `[0, 0, 0, 0]`: the line alone.
    pub tint: Color_Straight_Srgb_4xU8_RGBA,
}

/// How a child page laid out at a size of its own shows in its box
/// (`PageUi::set_child_page_size`): its layout drawn `scale` times as
/// large about `origin` (the box's corner, where the layout starts), then
/// moved by `offset` to the box's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageFit {
    pub origin: PointEpx,
    pub scale: f32,
    pub offset: PointEpx,
}

impl PageFit {
    /// The fit of a page laid out at `size` in a box at `rect`: as large as
    /// fits, never larger than it is times `zoom`, the box's, in the box's
    /// middle.
    pub fn of(size: SizeEpx, rect: RectEpx, zoom: f32) -> PageFit {
        let scale: f32 = if size.w > Epx::ZERO && size.h > Epx::ZERO { (rect.w / size.w).min(rect.h / size.h).clamp(0.0, zoom) } else { zoom };
        PageFit { origin: PointEpx { x: rect.x, y: rect.y }, scale, offset: PointEpx { x: (rect.w - size.w * scale) / 2.0, y: (rect.h - size.h * scale) / 2.0 } }
    }

    /// `at`, a point of the window, as the page's layout has it.
    pub fn to_page(self, at: PointEpx) -> PointEpx {
        if self.scale <= 0.0 {
            return at;
        }
        PointEpx { x: self.origin.x + (at.x - self.origin.x - self.offset.x) / self.scale, y: self.origin.y + (at.y - self.origin.y - self.offset.y) / self.scale }
    }

    /// `at`, a point of the page's layout, as the window shows it.
    pub fn to_window(self, at: PointEpx) -> PointEpx {
        PointEpx { x: self.origin.x + (at.x - self.origin.x) * self.scale + self.offset.x, y: self.origin.y + (at.y - self.origin.y) * self.scale + self.offset.y }
    }
}

/// Where a page is drawn this frame against where it is laid out:
/// moved by the offset, in epx, faded to `alpha`, and turned as `turn`
/// says. A host's own slide sets it. A program sets it from what the
/// page's `page_transition` does to the whole page, and for a child
/// page in a node that an anim moves or turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PagePose {
    pub offset_x: Epx,
    pub offset_y: Epx,
    pub alpha: f32,
    /// The turn of the box the page is in. `None`: upright.
    pub turn: Option<PageTurn>,
}

impl PagePose {
    /// In place, not faded, upright: what a pose is made from with
    /// `..PagePose::IN_PLACE`.
    pub const IN_PLACE: PagePose = PagePose { offset_x: Epx::ZERO, offset_y: Epx::ZERO, alpha: 1.0, turn: None };

    /// Two poses as one: offsets added, alphas multiplied, and the turn
    /// of `second`, else that of `first`: the renderer keeps one turn,
    /// the nearest. `None`: in place, not faded.
    pub fn both(first: Option<PagePose>, second: Option<PagePose>) -> Option<PagePose> {
        match (first, second) {
            (Some(a), Some(b)) => Some(PagePose { offset_x: a.offset_x + b.offset_x, offset_y: a.offset_y + b.offset_y, alpha: a.alpha * b.alpha, turn: b.turn.or(a.turn) }),
            (a, b) => a.or(b),
        }
    }
}

/// The turn a child page is drawn under: that of the box it is in, as
/// an anim or a `page_transition` of the box's page turns that box or a
/// box around it (`gogo_ui::drawn_turn`), in the window's epx.
///
/// A box of the child page that turns by itself keeps its own turn and
/// loses this one: the renderer keeps one turn for a box, the nearest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageTurn(Draw);

impl PageTurn {
    /// The same turn, moved with the page whose box it is of.
    fn moved(self, dx: Epx, dy: Epx) -> PageTurn {
        PageTurn(self.0.posed(dx, dy, 1.0))
    }

    /// The commands that open and close the turn around a page's list.
    /// A turn in 3D turns the clips inside it too: what cuts the page
    /// at its box turns with the box.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) fn push_and_pop(self) -> (Draw, Draw) {
        match self.0 {
            Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, .. } => (Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, is_clip_turned: true }, Draw::TurnPop),
            push => (push, Draw::RotatePop),
        }
    }
}

/// Where `PageUi::draw_to_texture` and `PageGpu::draw_to_texture` put a
/// node and its children on the texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TexturePlacement {
    /// Texture pixels per epx of the page. It need not be the screen's
    /// scale: a picture for a file is drawn at the file's.
    pub px_per_epx: PxPerEpx,
    /// The point of the page, in epx, at the texture's top left.
    pub origin_epx: PointEpx,
    pub size_px: WholeSizePx,
    /// `Some((degrees, pivot_epx))`: the node is drawn at this angle in
    /// place of its own rotation; a node with no rotation turns about the
    /// pivot. `None`: as the page shows it.
    pub turn: Option<(f32, PointEpx)>,
}

/// How far a plate's edge may sit inside page's edge and still count as
/// covering it, in epx: less than a device pixel on any screen.
const COVER_SLACK_EPX: Epx = Epx(0.01);

/// One gogo page: its state, its input and its last frame. It is laid out
/// again only when a state, the window's size or the scale changed.
pub struct PageUi {
    /// The page's `AdBanner` boxes, as the file wrote them. Empty for
    /// most pages. A box inside a `repeat` row is not among them.
    #[cfg(feature = "ads")]
    pub(crate) ad_banners: Vec<NodeId>,
    pub page: Page,
    pub runtime: Runtime,
    pub input: Input,
    /// The page's last frame: where every node sat and how it looked.
    ///
    /// Needed as one value so a hit test or a drawing never pairs the look
    /// of one frame with the rectangles of another.
    pub kept: KeptFrame,
    /// The last frame's draw commands, in paint order.
    pub draws: Vec<Draw>,
    /// What is drawn in the page's place while a slot of its
    /// `page_transition` shows it as strips of its picture
    /// (`each page_strip`): one command for each strip that shows.
    /// Read only while `is_drawn_as_strips`.
    pub strip_draws: Vec<Draw>,
    /// `strip_draws` is drawn in the page's place: a slot shows the page
    /// as strips, and their picture is made. `strip_draws` may be empty
    /// then: the strips of a page that comes show as each is due.
    pub is_drawn_as_strips: bool,
    /// The picture of the page its strips are cut from, while the
    /// renderer holds it.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) strip_picture: Option<ImageKey>,
    /// A node that is painted above this page's child pages, with
    /// everything inside it. `None` = the whole page is painted below
    /// them.
    ///
    /// Needed because a child page is painted after its whole parent, and
    /// a parent may have a part that belongs on top of the child: a back
    /// button over a screen the child fills. `draws` leaves that node out,
    /// `top_draws` holds it, and a press on it goes to this page
    /// (`hits_above_children`).
    pub above_children: Option<NodeId>,
    /// The draw commands of `above_children`; empty without one.
    pub top_draws: Vec<Draw>,
    /// What the last layout was for: the size in device pixels, the scale
    /// and the viewport.
    laid_out_for: (WholeSizePx, PxPerEpx, Option<RectEpx>),
    /// Whether the page takes a touch that lands on none of its nodes. A
    /// dialog does: a tap beside its buttons stays with it. A toolbar does
    /// not: the finger goes on to what is under it.
    pub is_modal: bool,
    /// Where the page is drawn this frame; `None` = in place, not faded.
    pub pose: Option<PagePose>,
    /// How the page shows in its box when the box gave it a size of its
    /// own (`set_child_page_size`): smaller, in the box's middle. `None`
    /// for any other page.
    pub(crate) fit: Option<PageFit>,
    /// Where the window shows the screen of a page laid out at a size of
    /// its own (`set_child_page_size`), moved with its box; `None` for any
    /// other page. As on a device, nothing of the page shows past it, and
    /// a press or a pointing tool past it finds none of its boxes.
    pub(crate) screen: Option<RectEpx>,
    /// The boxes of this page that give their child page a size of its
    /// own, with that size (`set_child_page_size`).
    child_sizes: Vec<(NodeId, SizeEpx)>,
    /// The boxes of this page that say their child page's size class, with
    /// that class (`set_child_page_class`).
    child_classes: Vec<(NodeId, ScreenClass)>,
    /// The keys the page hears before the control that has the keyboard
    /// (`hear_first`).
    first_keys: Vec<gogo_ui::Key>,
    /// The page hears every key first (`hear_every_key_first`).
    hears_every_key_first: bool,
    /// The boxes of this page whose child page's layouts it hears of
    /// (`hear_layouts_of`).
    heard: Vec<NodeId>,
    /// The boxes that show another program (`inside::GuestBox`).
    pub(crate) guest_inputs: crate::guest_input::GuestInputs,
    /// The boxes a tool marked, each with how it shows (`set_marks`).
    marks: Vec<(NodeId, MarkLook)>,
    /// The parts of boxes a tool marked (`set_marks_in`).
    marks_in: Vec<(NodeId, RectEpx, MarkLook)>,
    /// The box a tool asked about (`explain_size_of`): each layout tells
    /// why it has its size.
    explained: Option<NodeId>,
    /// Why `explained` has its size, as the last layout placed it
    /// (`size_story`).
    size_story: Option<SizeStory>,
    /// The rectangle the page lays out in, in epx; `None` = the whole
    /// window. The program sets it for a child page and for a backdrop
    /// page shown in a box, on whole device pixels.
    pub viewport: Option<RectEpx>,
    /// Surface of the page that asked for the mouse at its last layout
    /// (`Runtime::mouse_capture`). Kept so a layout tells the program
    /// only when it changed.
    pub(crate) mouse_capture_seen: Option<NodeId>,
    /// True from a layout of the page until the program called its
    /// `Page::after_layout` for it.
    pub(crate) is_layout_new: bool,
    /// How many times the page was laid out.
    ///
    /// Needed by warming (`Program::warm_piece`): a page laid out again
    /// may show other texts and pictures, and is warmed again.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) layouts: u32,
    /// Pictures page's code made (`set_picture`), one per Surface.
    pub(crate) code_pictures: Vec<CodePicture>,
    /// True once page's code picked its own theme variant
    /// (`set_theme_variant`): the program's (`Nav::set_theme_variant`)
    /// passes it by.
    pub(crate) has_own_theme_variant: bool,
    /// True once page's code picked its own accent (`set_accent`): the
    /// program's (`Nav::set_accent`) passes it by.
    pub(crate) has_own_accent: bool,
    /// The `release=unused` pictures page's code wrote as an Image's
    /// `source=`, each once, as of page's last layout.
    ///
    /// Needed to see one go: a picture page's code wrote over (a sticker
    /// sheet another category's sheet replaced) may be shown by no page
    /// any more, and then the program frees it (`PICTURE_LET_GO`). The
    /// page's code asks nothing.
    written_releasable: Vec<ImageKey>,
    /// `written_releasable` of the layout being made, swapped in at its
    /// end: kept, so a layout allocates nothing.
    written_releasable_next: Vec<ImageKey>,
    /// `UiAssets::picture_motion_ends_version` of the list this page's
    /// runtime has; 0 before it has any.
    picture_motion_ends_seen: u32,
    /// Where the person pressed, in the window, to open the page.
    /// `None`: a key or the program's own code opened it.
    ///
    /// Needed for Back: a wave that starts where the person pressed
    /// (`$item.distance_from_tap`, `order=from_tap`) goes back to the
    /// place it came from, not to the back button.
    pub(crate) opened_at: Option<PointEpx>,
    /// The press the page's `back_exit` or `back_enter` plays from, set
    /// as a page leaves, for that page and the one that comes back:
    /// `opened_at` of the page that leaves.
    pub(crate) back_press: Option<PointEpx>,
    /// Textures page's code handed over (`set_picture_texture`), one per
    /// Surface.
    #[cfg(feature = "gpu")]
    pub(crate) picture_textures: Vec<PictureTexture>,
    /// What the page's code draws in each `Surface draw=gpu` that showed, one
    /// per Surface (`Program::ask_surface_changes`).
    #[cfg(feature = "gpu")]
    pub(crate) surface_contents: Vec<SurfaceContent>,
    /// The `window=` each Surface shown a slice of a texture got, one per
    /// Surface that ever was (`PageUi::write_window`).
    #[cfg(feature = "gpu")]
    pub(crate) windows: Vec<WindowWrite>,
    /// Keys of pictures page's code took off their Surfaces
    /// (`clear_picture`) since the last GPU frame: pixels' keys first,
    /// textures' keys second. The next GPU frame takes them off the
    /// renderer.
    #[cfg(feature = "gpu")]
    pub(crate) cleared_pictures: (Vec<ImageKey>, Vec<ImageKey>),
    /// Format of the pass page's GPU frame is drawn in
    /// (`PageUi::target_format`). `None` before page's first GPU frame.
    #[cfg(feature = "gpu")]
    pub(crate) target_format: Option<wgpu::TextureFormat>,
    /// Format of the depth buffer of that pass (`PageUi::depth_format`).
    /// `None`: the pass has none, or page had no GPU frame yet.
    #[cfg(feature = "gpu")]
    pub(crate) depth_format: Option<wgpu::TextureFormat>,
}

/// Picture a page's code made for one `Surface draw=picture`: its
/// pixels, kept until a GPU frame uploads them, and after, so a renderer
/// made new gets them again.
pub(crate) struct CodePicture {
    pub(crate) node: NodeId,
    /// Key the Surface shows it under. `None` until program's next frame.
    pub(crate) key: Option<ImageKey>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Straight alpha, sRGB, four bytes a pixel (R, G, B, A), row by row.
    pub(crate) rgba: Vec<u8>,
    /// True from `set_picture` until program's next frame, which hands
    /// layout the size.
    pub(crate) is_size_new: bool,
    /// True once a GPU frame uploaded these pixels.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) is_uploaded: bool,
}

/// Texture a page's code handed over for one `Surface draw=picture`.
/// The renderer samples it where the Surface is: no copy.
#[cfg(feature = "gpu")]
pub(crate) struct PictureTexture {
    pub(crate) node: NodeId,
    /// Key the Surface shows it under. `None` until the GPU frame that
    /// hands the texture to the renderer.
    pub(crate) key: Option<ImageKey>,
    /// Page's texture: a handle to it, not a copy of its pixels.
    pub(crate) texture: wgpu::Texture,
    /// True from `set_picture_texture` with another texture until a GPU
    /// frame handed it to the renderer.
    pub(crate) is_new: bool,
    /// `Pixels::Changed` from `set_picture_texture` with that until a GPU frame
    /// told the renderer.
    pub(crate) pixels: gogo_wgpu::Pixels,
}

/// What a page's code draws in one `Surface draw=gpu`.
#[cfg(feature = "gpu")]
pub(crate) struct SurfaceContent {
    pub(crate) surface: gogo_ui::GpuSurface,
    pub(crate) content: gogo_wgpu::ContentId,
    /// The frame that asked the page last (`WindowPages::gpu_frames`).
    pub(crate) asked_in_frame: u64,
}

/// The `window=` a page wrote on one Surface for a slice of a texture
/// (`PageUi::set_picture_texture`).
#[cfg(feature = "gpu")]
pub(crate) struct WindowWrite {
    pub(crate) node: NodeId,
    /// Where the node's two spans of four numbers start in the page's
    /// value table.
    pub(crate) first: u32,
    /// The span the last write used, 0 or 1: the next write takes the
    /// other, so the written value always differs from the one before.
    pub(crate) span: u32,
    /// The rectangle written, `None` once taken back.
    pub(crate) window: Option<[u32; 4]>,
}

impl PageUi {
    pub fn new(page: Page) -> PageUi {
        let runtime: Runtime = Runtime::new(&page);
        PageUi {
            #[cfg(feature = "ads")]
            ad_banners: ad_banners_of(&page),
            page,
            runtime,
            input: Input::new(),
            kept: KeptFrame::default(),
            draws: Vec::new(),
            strip_draws: Vec::new(),
            is_drawn_as_strips: false,
            strip_picture: None,
            above_children: None,
            top_draws: Vec::new(),
            laid_out_for: (WholeSizePx::new(0, 0), PxPerEpx(0.0), None),
            is_modal: false,
            pose: None,
            fit: None,
            screen: None,
            child_sizes: Vec::new(),
            child_classes: Vec::new(),
            first_keys: Vec::new(),
            hears_every_key_first: false,
            heard: Vec::new(),
            guest_inputs: Default::default(),
            marks: Vec::new(),
            marks_in: Vec::new(),
            explained: None,
            size_story: None,
            viewport: None,
            mouse_capture_seen: None,
            is_layout_new: false,
            layouts: 0,
            code_pictures: Vec::new(),
            has_own_theme_variant: false,
            has_own_accent: false,
            written_releasable: Vec::new(),
            written_releasable_next: Vec::new(),
            picture_motion_ends_seen: 0,
            opened_at: None,
            back_press: None,
            #[cfg(feature = "gpu")]
            picture_textures: Vec::new(),
            #[cfg(feature = "gpu")]
            surface_contents: Vec::new(),
            #[cfg(feature = "gpu")]
            windows: Vec::new(),
            #[cfg(feature = "gpu")]
            cleared_pictures: (Vec::new(), Vec::new()),
            #[cfg(feature = "gpu")]
            target_format: None,
            #[cfg(feature = "gpu")]
            depth_format: None,
        }
    }

    /// A page from what `gogo_ui::build_pages` wrote when the program was
    /// built.
    pub fn from_static(page: &'static StaticPage) -> PageUi {
        PageUi::new(Page::from_static(page))
    }

    /// Brings the page in step with its `.gogo` file, when the file says
    /// something else than the page shows. The page keeps its state: its
    /// scroll positions, its arrangement, what code wrote, its list rows.
    ///
    /// A host calls it for every page before a frame. With nothing saved
    /// it costs one comparison, and without the cargo feature `hot-reload`
    /// nothing.
    ///
    /// Returns `Ok(true)` when the page shows its file again, and why a
    /// save cannot be shown, with the file and the line. The page then
    /// stays as it was.
    pub fn refresh(&mut self, reload: &mut Reloader) -> Result<bool, Refused> {
        let is_in_step: bool = reload.refresh(&mut self.page, &mut self.runtime)?;
        if is_in_step {
            self.laid_out_for = (WholeSizePx::new(0, 0), PxPerEpx(0.0), None);
            #[cfg(feature = "ads")]
            {
                self.ad_banners = ad_banners_of(&self.page);
            }
            #[cfg(feature = "gpu")]
            self.write_windows_again();
            self.input.show_caret(&self.page, &mut self.runtime);
        }
        Ok(is_in_step)
    }

    /// Marks in `live` every picture this page can show without code
    /// writing it again (`mark_page_pictures`).
    pub fn mark_pictures(&self, live: &mut [bool]) {
        mark_page_pictures(&self.page, &self.runtime, live);
    }

    /// Device pixels per view epx at the last layout; 1 before the first.
    pub(crate) fn laid_out_px_per_epx(&self) -> PxPerEpx {
        if self.laid_out_for.1.0 > 0.0 { self.laid_out_for.1 } else { PxPerEpx(1.0) }
    }

    /// Lays the page out and fills `draws`, when something changed since
    /// the last time. `size` is in device pixels.
    pub fn relayout(&mut self, size: WholeSizePx, px_per_epx: PxPerEpx, assets: &UiAssets) {
        if !self.runtime.dirty && self.laid_out_for == (size, px_per_epx, self.viewport) {
            return;
        }
        let viewport: RectEpx = self.viewport.unwrap_or(RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: Px(size.w as f32) / px_per_epx, h: Px(size.h as f32) / px_per_epx });
        // Here and not at every frame: no touch reaches a page before
        // its first layout, and a new scale lays every page out again.
        self.input.set_px_per_epx(px_per_epx);
        let measure = assets.page_measure(px_per_epx);
        // Above the rest of the page, and above every page: the node
        // page's code named, and each shared item that is held or flies.
        let top: Option<NodeId> = self.above_children.or_else(|| self.runtime.page_shared_lifted().first().copied());
        if top.is_none() {
            self.top_draws.clear();
        }
        self.kept.frame_retained(&mut self.runtime, &mut self.page, viewport, &measure, &mut self.draws, top.map(|top| (top, &mut self.top_draws)));
        self.is_drawn_as_strips = self.runtime.page_strip_draws(&self.page, &mut self.strip_draws);
        // The box a tool asked about, told by the layout that placed it.
        self.size_story = self.explained.filter(|node| node.index() < self.page.nodes.len()).map(|node| gogo_ui::size_story(&self.page, self.kept.look(), viewport, &measure, node));
        self.is_layout_new = true;
        self.layouts = self.layouts.wrapping_add(1);
        let surface_asks: u8 = if self.runtime.has_surface_to_draw() { SURFACE_ASKS } else { 0 };
        let pane_window_news: u8 = if self.runtime.take_pane_windows_news() { PANE_WINDOW_NEWS } else { 0 };
        assets.layout_news.set(assets.layout_news.get() | LAYOUT_RAN | surface_asks | pane_window_news);
        if self.runtime.mouse_capture() != self.mouse_capture_seen {
            self.mouse_capture_seen = self.runtime.mouse_capture();
            assets.note_mouse_capture_news();
        }
        self.note_written_releasable(assets);
        self.laid_out_for = (size, px_per_epx, self.viewport);
    }

    /// Reads which `release=unused` pictures page's code writes now, and
    /// says `PICTURE_LET_GO` when one it wrote at its layout before is no
    /// longer among them.
    ///
    /// Needed so a picture code swapped out is freed with no ask from the
    /// code (a sticker sheet after a switch of category): only the
    /// program can free it, after it checked that no page shows it.
    ///
    /// Reads what page's code wrote, once a layout; a picture that is not
    /// `release=unused` (a sprite swapped every frame) is passed over, so
    /// it never makes the program look for pictures to free.
    fn note_written_releasable(&mut self, assets: &UiAssets) {
        let next: &mut Vec<ImageKey> = &mut self.written_releasable_next;
        next.clear();
        for (_, prop) in &self.runtime.writes {
            if prop.key != PropKey::Source {
                continue;
            }
            if let Value::VImage(key) = gogo_ui::runtime::deref(&self.page, self.runtime.variant, prop.value) {
                let picture: ImageKey = self.page.picture_of(key);
                if assets.images.can_release(picture) && !next.contains(&picture) {
                    next.push(picture);
                }
            }
        }
        if self.written_releasable.iter().any(|picture| !next.contains(picture)) {
            assets.layout_news.set(assets.layout_news.get() | PICTURE_LET_GO);
        }
        std::mem::swap(&mut self.written_releasable, &mut self.written_releasable_next);
    }

    /// One frame of this page, `dt` seconds after the last: page takes
    /// `platform`, moves its animations, and lays out again if something
    /// changed. `size` is in device pixels.
    ///
    /// Returns true while something still moves.
    pub fn frame(&mut self, dt: f32, size: WholeSizePx, px_per_epx: PxPerEpx, platform: &PagePlatform, assets: &UiAssets) -> bool {
        platform.apply(&self.page, &mut self.runtime);
        // Before the anims move: a play of a picture runs for as long as
        // the picture's file says.
        if self.picture_motion_ends_seen != assets.picture_motion_ends_version {
            self.picture_motion_ends_seen = assets.picture_motion_ends_version;
            self.runtime.set_picture_motion_ends(assets.picture_motion_ends.iter().copied());
            self.runtime.set_picture_accessibility_names(assets.picture_accessibility_names.iter().map(|(picture, name)| (*picture, &**name)));
        }
        let mut is_moving: bool = self.runtime.tick(&mut self.page, dt);
        if self.kept.is_laid_out() {
            is_moving |= self.input.tick(&self.page, &mut self.runtime, self.kept.frame(), dt);
        }
        self.relayout(size, px_per_epx, assets);
        // Asked after the layout: a glide that this frame's write
        // started there must keep the frames coming.
        is_moving | self.runtime.is_moving()
    }

    /// Where `node` is drawn this frame against where it is laid out:
    /// page's own pose, and what anims on node and on the nodes it sits
    /// under do together. `None`: in place, not faded, or page has no
    /// frame yet.
    ///
    /// Needed for what is drawn in a node's rectangle and is not the
    /// page's own node: a child page set there.
    #[inline]
    pub fn drawn_pose(&self, node: impl NodeName) -> Option<PagePose> {
        self.drawn_pose_by_id(node.node())
    }

    /// What `drawn_pose` does, by the id of the node.
    fn drawn_pose_by_id(&self, node: NodeId) -> Option<PagePose> {
        if !self.kept.is_laid_out() {
            return None;
        }
        let shift: gogo_ui::DrawnShift = gogo_ui::drawn_shift(&self.page, self.kept.frame(), node);
        // The turn is in this page's layout: moved with the page.
        let turn: Option<PageTurn> = gogo_ui::drawn_turn(&self.page, self.kept.frame(), node).map(|turn| {
            let (dx, dy): (Epx, Epx) = self.pose.map_or((Epx::ZERO, Epx::ZERO), |pose| (pose.offset_x, pose.offset_y));
            PageTurn(turn).moved(dx, dy)
        });
        let within_page: Option<PagePose> = if shift == gogo_ui::DrawnShift::NONE && turn.is_none() { None } else { Some(PagePose { offset_x: shift.offset_x, offset_y: shift.offset_y, alpha: shift.opacity, turn }) };
        PagePose::both(self.pose, within_page)
    }

    /// Where anims have page's root now, and how solid. `None`: in
    /// place, not faded.
    ///
    /// Needed by a program: it moves page's finished picture there,
    /// where gogo would draw every node again on each frame.
    pub fn root_pose(&self) -> Option<PagePose> {
        let shift: gogo_ui::DrawnShift = self.runtime.root_pose();
        if shift == gogo_ui::DrawnShift::NONE { None } else { Some(PagePose { offset_x: shift.offset_x, offset_y: shift.offset_y, alpha: shift.opacity, turn: None }) }
    }

    /// Whether the page's root shows at all.
    pub fn is_shown(&self) -> bool {
        self.kept.is_laid_out() && !self.kept.look().gone(&self.page, NodeId::new(0)) && !self.kept.look().hidden(&self.page, NodeId::new(0))
    }

    /// Whether anything of this page is under `at`, in epx. The
    /// page's root counts.
    ///
    /// The boxes of a pane window of its Docks count too
    /// (`gogo_ui::Runtime::pane_window_at`): they lie beside the page, where
    /// the window that shows them sends its points.
    pub fn covers(&self, at: PointEpx) -> bool {
        self.is_shown() && self.screen.is_none_or(|screen| screen.contains(at)) && (self.kept.rects()[0].contains(self.to_page(at)) || self.runtime.pane_window_at(self.to_page(at)).is_some())
    }

    /// Gives the child page of box `node` a size of its own: it is laid
    /// out at `size` as on a device of that size (its `when screen.…`
    /// looks as there, no safe area), and drawn smaller to fit the box,
    /// in its middle, never larger than it is. A press on it reaches the
    /// box it lands on. `None` gives it the box's size again.
    ///
    /// Needed by a tool that shows how a page looks on a phone, a tablet
    /// or a window, whatever room its pane has.
    ///
    /// Gotcha: a child page of that page, in a box of its own, is not
    /// made smaller with it.
    pub fn set_child_page_size(&mut self, node: impl NodeName, size: Option<SizeEpx>) {
        let node: NodeId = node.node();
        let was: Option<SizeEpx> = self.child_page_size(node);
        self.child_sizes.retain(|(of, _)| *of != node);
        if let Some(size) = size {
            self.child_sizes.push((node, size));
        }
        if was != size {
            self.runtime.dirty = true;
        }
    }

    /// The size box `node` gives its child page (`set_child_page_size`);
    /// `None`: the box's own.
    pub fn child_page_size(&self, node: impl NodeName) -> Option<SizeEpx> {
        let node: NodeId = node.node();
        self.child_sizes.iter().find(|(of, _)| *of == node).map(|(_, size)| *size)
    }

    /// Says the size class of the child page of box `node`: its `when
    /// screen.<class>` lines hold whatever its size, and no other class's.
    /// `None`: the class its size has. Upright or on its side stays what its
    /// size says.
    ///
    /// Needed by a tool that shows each look a page has, also one that no
    /// size the tool gives it would bring (`set_child_page_size`).
    pub fn set_child_page_class(&mut self, node: impl NodeName, class: Option<ScreenClass>) {
        let node: NodeId = node.node();
        let was: Option<ScreenClass> = self.child_page_class(node);
        self.child_classes.retain(|(of, _)| *of != node);
        if let Some(class) = class {
            self.child_classes.push((node, class));
        }
        if was != class {
            self.runtime.dirty = true;
        }
    }

    /// The size class box `node` says its child page has
    /// (`set_child_page_class`); `None`: the one its size has.
    pub fn child_page_class(&self, node: impl NodeName) -> Option<ScreenClass> {
        let node: NodeId = node.node();
        self.child_classes.iter().find(|(of, _)| *of == node).map(|(_, class)| *class)
    }

    /// From now on the page hears each of `keys`, pressed with no Ctrl, Alt or
    /// Shift, before the control of it that has the keyboard, as a shortcut
    /// (`Page::shortcut`): one it returns false for goes on to the control.
    /// `&[]`: none any more.
    ///
    /// Needed by a page that shows a list beside a text while it is typed in:
    /// Down and Enter are the list's as long as it is open, every letter stays
    /// the text's.
    pub fn hear_first(&mut self, keys: &[gogo_ui::Key]) {
        self.first_keys.clear();
        self.first_keys.extend_from_slice(keys);
    }

    /// While `is_on`, the page hears every key before the control of it that has
    /// the keyboard, whatever is held with it, as a shortcut (`Page::shortcut`):
    /// one it returns false for does what it does otherwise.
    ///
    /// Needed by a page that shows something until the next key, whichever that
    /// is: "Press Esc again to stop, any other key to dismiss".
    ///
    /// Gotcha: Escape is the back request (`Page::back`), and a key pressed in a
    /// `Menu` that is open is the menu's.
    pub fn hear_every_key_first(&mut self, is_on: bool) {
        self.hears_every_key_first = is_on;
    }

    /// Whether the page hears `key`, pressed with `mods` held, before its
    /// control that has the keyboard (`hear_first`, `hear_every_key_first`).
    pub(crate) fn does_hear_first(&self, key: gogo_ui::Key, mods: gogo_ui::Mods) -> bool {
        self.hears_every_key_first || (mods == gogo_ui::Mods::NONE && self.first_keys.contains(&key))
    }

    /// Marks each box of `marks`: a line around it and a tint over it, as
    /// its look says, over the page and its child pages, the later marks over
    /// the earlier ones, where the frame that draws them puts the box. `&[]`
    /// takes every mark away. A box that is gone shows none, and what of a
    /// box its list cuts off has none there.
    ///
    /// Needed by a tool that points at boxes of a page: the box under the
    /// mouse, the boxes a line of the page's file makes. Drawn from the
    /// same layout as the box, a mark never lags a box that moves.
    pub fn set_marks(&mut self, marks: &[(NodeId, MarkLook)]) {
        if self.marks != marks {
            self.marks.clear();
            self.marks.extend_from_slice(marks);
            self.runtime.dirty = true;
        }
    }

    /// The boxes a tool marked, each with how it shows (`set_marks`).
    pub fn marks(&self) -> &[(NodeId, MarkLook)] {
        &self.marks
    }

    /// Marks parts of the box `node` as `set_marks` does boxes, over all of
    /// those: each a rectangle from the box's corner, cut to the box. `&[]` takes
    /// away the ones in this box.
    ///
    /// Needed over what has no boxes on this page: another program
    /// (`inside::GuestBox`), a picture.
    pub fn set_marks_in(&mut self, node: impl NodeName, marks: &[(RectEpx, MarkLook)]) {
        let node: NodeId = node.node();
        if !self.marks_in(node).eq(marks.iter().copied()) {
            self.marks_in.retain(|(of, ..)| *of != node);
            self.marks_in.extend(marks.iter().map(|&(part, look)| (node, part, look)));
            self.runtime.dirty = true;
        }
    }

    /// The parts of `node` a tool marked (`set_marks_in`).
    pub fn marks_in(&self, node: impl NodeName) -> impl Iterator<Item = (RectEpx, MarkLook)> + '_ {
        let node: NodeId = node.node();
        self.marks_in.iter().filter(move |(of, ..)| *of == node).map(|&(_, part, look)| (part, look))
    }

    /// Whether this page hears of each layout of the child page in its box
    /// `node` (`Page::after_layout`), in the frame it is drawn. A new child
    /// page in that box is heard too.
    ///
    /// Needed by a tool that tells something of a page it shows that the
    /// page's layout decides: which of its boxes take the mouse
    /// (`input_boxes`).
    pub fn hear_layouts_of(&mut self, node: impl NodeName, hears: bool) {
        let node: NodeId = node.node();
        self.heard.retain(|heard| *heard != node);
        if hears {
            self.heard.push(node);
        }
    }

    /// Whether the page hears of the layouts of the child page in its box
    /// `node` (`hear_layouts_of`).
    pub(crate) fn hears_layouts_of(&self, node: NodeId) -> bool {
        self.heard.contains(&node)
    }

    /// Asks each layout of the page to tell why `node` has its size
    /// (`size_story`); `None` stops it. The page is laid out at its next
    /// frame. A page made again from its file with the same boxes
    /// (`FileOnlyPage::keeping_state`) keeps the ask.
    ///
    /// Needed by a tool that explains a box picked in a page it shows as
    /// a child page: the story is told by the layout that placed the box,
    /// and the page that shows it hears of each one (`Page::after_layout`)
    /// in the frame it is drawn.
    ///
    /// WARNING: each layout of the page lays it out once more for the
    /// story. For a tool, not for a program's own pages.
    pub fn explain_size_of(&mut self, node: Option<NodeId>) {
        if self.explained != node {
            self.explained = node;
            self.size_story = None;
            self.runtime.dirty = true;
        }
    }

    /// Why the box `explain_size_of` names has its size, as the page's
    /// last layout placed it. `None` before that layout, and with no box
    /// named.
    pub fn size_story(&self) -> Option<&SizeStory> {
        self.size_story.as_ref()
    }

    /// The box a tool asked the page to explain (`explain_size_of`).
    pub(crate) fn explained(&self) -> Option<NodeId> {
        self.explained
    }

    /// Writes what draws the marks of the page's boxes (`set_marks`,
    /// `set_marks_in`) after the commands of `out`, as the window shows them.
    #[cfg(feature = "gpu")]
    pub(crate) fn push_marks(&self, out: &mut Vec<Draw>) {
        if self.marks.is_empty() && self.marks_in.is_empty() {
            return;
        }
        let scale: f32 = self.fit.map_or(1.0, |fit| fit.scale).max(0.01);
        out.extend(self.screen.map(Draw::ClipPush));
        let boxes = self.marks.iter().map(|&(node, look)| (node, None, look));
        for (node, part, look) in boxes.chain(self.marks_in.iter().map(|&(node, part, look)| (node, Some(part), look))) {
            let Some(shown) = gogo_ui::drawn_box(&self.page, self.kept.frame(), node) else { continue };
            let rect: RectEpx = part.map_or(shown.rect, |part| RectEpx { x: shown.rect.x + part.x, y: shown.rect.y + part.y, ..part }.intersect(&shown.rect));
            if rect.w <= Epx::ZERO || rect.h <= Epx::ZERO {
                continue;
            }
            let mark: Draw = Draw::Quad { rect, color: look.tint, corner: Epx::ZERO, border: look.thickness / scale, border_color: look.line };
            let clip: Option<Draw> = shown.clip.map(Draw::ClipPush);
            out.extend(clip.into_iter().chain([mark]).map(|draw| self.shown_draw(&draw)));
            out.extend(clip.map(|_| Draw::ClipPop));
        }
        out.extend(self.screen.map(|_| Draw::ClipPop));
    }

    /// `at`, a point of the window in epx, as the page's own layout has it:
    /// itself, but on a page drawn smaller in its box (`PageFit`).
    pub fn to_page(&self, at: PointEpx) -> PointEpx {
        self.fit.map_or(at, |fit| fit.to_page(at))
    }

    /// `at`, a point of the page's own layout, as the window shows it:
    /// itself, but on a page drawn smaller in its box (`PageFit`).
    ///
    /// Needed to put something over a box of such a page where the
    /// window shows it: a press a test makes, a mark over the box a tool
    /// picked.
    pub fn to_window(&self, at: PointEpx) -> PointEpx {
        self.fit.map_or(at, |fit| fit.to_window(at))
    }

    /// How the page shows in its box, as its last frame laid it out:
    /// `None` when it has the box's own size (`set_child_page_size`).
    pub fn fit(&self) -> Option<PageFit> {
        self.fit
    }

    /// `draw`, a command of the page's list, as the window shows it:
    /// smaller as the page's fit says, then moved and faded as its pose
    /// says.
    #[cfg(feature = "gpu")]
    pub(crate) fn shown_draw(&self, draw: &Draw) -> Draw {
        let draw: Draw = match self.fit {
            Some(fit) => draw.scaled_about(fit.origin, fit.scale).posed(fit.offset.x, fit.offset.y, 1.0),
            None => *draw,
        };
        match self.pose {
            Some(pose) => draw.posed(pose.offset_x, pose.offset_y, pose.alpha),
            None => draw,
        }
    }

    /// True when page's root paints an opaque plate over page's whole
    /// rectangle: nothing under page shows through it.
    ///
    /// Reads last frame's first draw command: root's plate, when root has
    /// `background=`. False before first frame, for root with rounded
    /// corners, and for root that is turned or clipped.
    pub fn covers_viewport(&self) -> bool {
        let Some(Draw::Quad { rect, color, corner, .. }) = self.draws.first() else { return false };
        if !self.kept.is_laid_out() || *corner != Epx(0.0) || color.to_f32()[3] < 1.0 {
            return false;
        }
        let (size_px, px_per_epx, _) = self.laid_out_for;
        let whole: RectEpx = self.viewport.unwrap_or(RectEpx::at(PointEpx::ZERO, size_px.to_size_px() / px_per_epx));
        rect.x <= whole.x + COVER_SLACK_EPX && rect.y <= whole.y + COVER_SLACK_EPX && rect.x + rect.w >= whole.x + whole.w - COVER_SLACK_EPX && rect.y + rect.h >= whole.y + whole.h - COVER_SLACK_EPX
    }

    /// Color of root's `background=` when it is opaque.
    ///
    /// Needed by a start on a PC: the window is filled with first page's
    /// color before any frame is drawn (`window_color`), so this reads
    /// the page as its file wrote it and needs no frame.
    ///
    /// Does not look at root's size or corners, as `covers_viewport`
    /// does: before first frame root has no size.
    ///
    /// WARNING: works out every node's look and allocates for it. Call
    /// it once at a start, never in a frame.
    ///
    /// Returns None for root with no `background=` and for one that
    /// lets what is under it show through.
    pub fn root_background(&self) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        let look: Resolved = resolve(&self.page, &self.runtime);
        match look.prop(&self.page, NodeId::new(0), PropKey::Background) {
            Some(Value::VColor(color)) if color.0[3] == u8::MAX => Some(color),
            _ => None,
        }
    }

    /// True when a `Surface` of the page covers page's whole rectangle:
    /// the program's code draws the page's picture there.
    ///
    /// Needed by the debug check of a page's `KIND`: gogo cannot see what
    /// code draws, so a full-screen page that says so with a Surface
    /// over all of it is taken at its word. False before first frame.
    pub fn has_surface_over_viewport(&self) -> bool {
        if !self.kept.is_laid_out() {
            return false;
        }
        let (size_px, px_per_epx, _) = self.laid_out_for;
        let whole: RectEpx = self.viewport.unwrap_or(RectEpx::at(PointEpx::ZERO, size_px.to_size_px() / px_per_epx));
        let look = self.kept.look();
        self.page.node_ids().filter(|node| self.page.nodes[*node].kind == Kind::Surface && !look.gone(&self.page, *node) && !look.hidden(&self.page, *node)).any(|node| {
            let rect: RectEpx = self.kept.rects()[node.index()];
            rect.x <= whole.x + COVER_SLACK_EPX && rect.y <= whole.y + COVER_SLACK_EPX && rect.x + rect.w >= whole.x + whole.w - COVER_SLACK_EPX && rect.y + rect.h >= whole.y + whole.h - COVER_SLACK_EPX
        })
    }

    /// Whether a right click at `at` opens a `Menu` of this page.
    pub(crate) fn opens_menu_at(&self, at: PointEpx) -> bool {
        self.screen.is_none_or(|screen| screen.contains(at)) && gogo_ui::Input::opens_menu_at(&self.page, &self.runtime, self.kept.frame(), self.to_page(at))
    }

    /// The node under `at` that takes input, if any.
    pub fn hit(&self, at: PointEpx) -> Option<NodeId> {
        if self.screen.is_some_and(|screen| !screen.contains(at)) {
            return None;
        }
        hit(&self.page, self.kept.frame(), self.to_page(at), false)
    }

    /// The node a turn of the wheel at `at` is for, if any: as `hit`, with no
    /// place beside a `Splitter` counted.
    ///
    /// Needed because a `Splitter` takes a press a little beside its line, and
    /// the scroll bar of the list there runs along that line: the wheel over
    /// the bar is the list's.
    pub(crate) fn hit_by_wheel(&self, at: PointEpx) -> Option<NodeId> {
        if self.screen.is_some_and(|screen| !screen.contains(at)) {
            return None;
        }
        gogo_ui::hit_under_splitters(&self.page, self.kept.frame(), self.to_page(at), false, Epx::ZERO)
    }

    /// The innermost box drawn under `at`, a point of the window, whether
    /// it takes input or not: a Label, a plate, a Button.
    ///
    /// Needed by a tool that points at the boxes of a page: a Label takes
    /// no press, and `hit` passes it.
    pub fn box_at(&self, at: PointEpx) -> Option<NodeId> {
        if self.screen.is_some_and(|screen| !screen.contains(at)) {
            return None;
        }
        hit(&self.page, self.kept.frame(), self.to_page(at), true)
    }

    /// Every box drawn under `at`, a point of the window, the one on top
    /// first (`box_at` is the first), written into `out`.
    ///
    /// Needed by a tool that points at the boxes of a page: a click again
    /// at the same place goes on to the box under the one it picked.
    pub fn boxes_at(&self, at: PointEpx, out: &mut Vec<NodeId>) {
        boxes_at(&self.page, self.kept.frame(), self.to_page(at), out);
    }

    /// Every box of the page that a press or the wheel lands on, lowest
    /// first, written into `out`: a Button, a list, a Panel with
    /// `interactive=true`. Not one that is hidden.
    ///
    /// Needed by a tool that shows what takes the mouse (`set_marks`).
    pub fn input_boxes(&self, out: &mut Vec<NodeId>) {
        input_boxes(&self.page, self.kept.frame(), out);
    }

    /// Whether `node` shows something of its own: words, a picture, a
    /// control, a plate or a border. A box that only places others does not.
    ///
    /// Needed by a tool that points at what a person sees (`boxes_at` lists
    /// the boxes that show nothing too).
    pub fn shows_itself(&self, node: impl NodeName) -> bool {
        shows_itself(&self.page, self.kept.frame(), node.node())
    }

    /// Gives the keyboard to `node` of this page alone (`Host::focus`).
    ///
    /// Returns the events the hand-over raised: a field that had the
    /// keyboard commits its text (`on:change`).
    pub(crate) fn focus(&mut self, node: impl NodeName) -> EventList {
        self.input.focus_on(&self.page, &mut self.runtime, self.kept.frame(), Some(node.node()))
    }

    /// Whether `at` is on the `above_children` node or inside it.
    ///
    /// Needed so a finger that lands on a part painted over a child page
    /// goes to this page, and not to the child whose rectangle covers the
    /// same spot.
    pub fn hits_above_children(&self, at: PointEpx) -> bool {
        match self.above_children {
            Some(top) => self.hit(at).is_some_and(|node| self.page.is_under(node, top)),
            None => false,
        }
    }
}

#[cfg(feature = "gpu")]
impl PageUi {
    /// Draws `node` and everything inside it to a new texture, as the last
    /// `relayout` laid it out, with a renderer the caller names. A node
    /// that is hidden on screen is drawn too.
    ///
    /// Needed by a host that lays out and draws pages of its own: a
    /// picture made for a file is drawn by the same walk and the same
    /// renderer as the screen, so what the user sees is what the file
    /// gets. A page of a `Program` calls `draw_to_texture`, which names
    /// no renderer.
    ///
    /// WARNING: lay the page out first (`relayout`). A write since then is
    /// not drawn.
    ///
    /// Returns a tile with colors multiplied by alpha, transparent where
    /// nothing was drawn.
    #[inline]
    pub fn draw_to_texture_with(&self, renderer: &mut gogo_wgpu::UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, assets: &UiAssets, node: impl NodeName, place: TexturePlacement) -> gogo_wgpu::Tex_Tile_Premul_Srgb_4xU8_RGBA {
        self.draw_to_texture_with_by_id(renderer, device, queue, assets, node.node(), place)
    }

    /// What `draw_to_texture_with` does, by the id of the node.
    pub(crate) fn draw_to_texture_with_by_id(&self, renderer: &mut gogo_wgpu::UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, assets: &UiAssets, node: NodeId, place: TexturePlacement) -> gogo_wgpu::Tex_Tile_Premul_Srgb_4xU8_RGBA {
        debug_assert!(self.kept.is_laid_out(), "draw_to_texture before the page's first layout");
        let mut draws: Vec<Draw> = Vec::new();
        self.kept.subtree_draws(&self.page, node, &mut draws);
        if let Some((angle_deg, pivot_epx)) = place.turn {
            turn_draws(&mut draws, pivot_epx, angle_deg);
        }
        let mut text = assets.text.borrow_mut();
        renderer.render_to_texture(device, queue, &draws, &self.page, &mut text, assets.locale.as_deref(), place.px_per_epx, place.origin_epx, place.size_px)
    }
}

/// Turns the draw commands of one node to `angle_deg`: a node with a
/// rotation of its own gets this angle in its place, and a node without
/// one turns about `pivot_epx`.
///
/// Needed because the renderer keeps one rotation per quad, the innermost,
/// so a second rotation around the list would not add to the node's own.
#[cfg(feature = "gpu")]
fn turn_draws(draws: &mut Vec<Draw>, pivot_epx: PointEpx, angle_deg: f32) {
    if let Some(Draw::RotatePush { angle, .. }) = draws.first_mut() {
        *angle = angle_deg;
    } else if angle_deg != 0.0 {
        draws.insert(0, Draw::RotatePush { angle: angle_deg, cx: pivot_epx.x, cy: pivot_epx.y });
        draws.push(Draw::RotatePop);
    }
}

/// A page's id in its stack. It stays the same while other pages are
/// added and removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(usize);

impl PageId {
    pub fn index(self) -> usize {
        self.0
    }

    /// Id of the page in slot `index` of its stack.
    pub(crate) fn from_index(index: usize) -> PageId {
        PageId(index)
    }

    /// Id of no page: where a call needs an id and no page's function
    /// is running (a call of program's state).
    pub(crate) const NONE: PageId = PageId(usize::MAX);
}

/// The pages of one window, drawn in `order`, bottom first, and touched
/// from the top.
pub struct PageStack {
    pages: Vec<Option<PageUi>>,
    /// The pages that show this frame, bottom first. A page that is not in
    /// it stays alive, and is neither drawn nor touched.
    pub order: Vec<PageId>,
    /// The page that took each finger that is down, by the finger's id.
    touched: Vec<(u64, PageId)>,
    /// Whether a page was removed since `take_freed` was last asked.
    was_page_removed: bool,
    /// The host's windows follow the pointer
    /// (`Program::set_can_windows_follow_pointer`): each page hears it with
    /// its next touch.
    pub(crate) can_windows_follow_pointer: bool,
}

/// Every page of a stack but one (`PageStack::one_and_others`).
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) struct OtherPages<'a> {
    /// Pages with an id under the left-out page's.
    before: &'a [Option<PageUi>],
    /// Pages with an id over it.
    after: &'a [Option<PageUi>],
}

#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
impl<'a> OtherPages<'a> {
    /// Page `id`, unless it is the left-out page or was removed.
    pub(crate) fn get(&self, id: PageId) -> Option<&'a PageUi> {
        if id.0 < self.before.len() {
            return self.before[id.0].as_ref();
        }
        self.after.get(id.0.checked_sub(self.before.len() + 1)?)?.as_ref()
    }
}

/// Pages a host lays out and draws itself, beside a program's pages.
///
/// Needed because one renderer and one picture table serve both: a
/// program's picture loader uploads what the host's pages draw, and
/// keeps a `release=unused` picture a live page of the host names
/// (`Program::gpu_draw_beside`).
///
/// `PageStack` is one. A host with several stacks writes its own.
pub trait HostPages {
    /// Adds to `wanted` key of every picture the host's drawn pages show
    /// this frame.
    fn wanted_images(&self, wanted: &mut Vec<ImageKey>);
    /// Marks in `live`, by key index, every picture a live page of the
    /// host can show.
    fn mark_pictures(&self, live: &mut [bool]);
}

impl HostPages for PageStack {
    fn wanted_images(&self, wanted: &mut Vec<ImageKey>) {
        PageStack::wanted_images(self, wanted);
    }

    fn mark_pictures(&self, live: &mut [bool]) {
        PageStack::mark_pictures(self, live);
    }
}

/// What `PageStack::for_each_draws` calls with each page: its draw
/// commands, the page that owns their texts, and its pose.
pub type PageDrawsFn<'f, 'a> = dyn FnMut(&[Draw], &'a Page, Option<PagePose>) + 'f;

/// Adds to `out` the key of every picture `page` shows this frame, each
/// once: a picture node's (`Draw::Image`), and one in a text's line
/// (Markdown's `![words](res://…)` on a Label or a Document).
///
/// Needed so a picture the build holds is uploaded in the first frame
/// that shows it: a picture only a text names comes in no `Draw::Image`,
/// and it would never reach the GPU.
fn add_drawn_pictures(page: &PageUi, out: &mut Vec<ImageKey>) {
    for draw in &page.draws {
        match draw {
            Draw::Image { image, .. } => {
                if !out.contains(image) {
                    out.push(*image);
                }
            }
            Draw::RichText { rich, .. } => {
                for line_box in page.page.rich(*rich).boxes() {
                    if line_box.is_picture() && !out.contains(&line_box.image) {
                        out.push(line_box.image);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Default for PageStack {
    fn default() -> PageStack {
        PageStack::new()
    }
}

impl PageStack {
    pub fn new() -> PageStack {
        PageStack { pages: Vec::new(), order: Vec::new(), touched: Vec::new(), was_page_removed: false, can_windows_follow_pointer: false }
    }

    /// Adds a page on top of the order.
    pub fn add(&mut self, page: PageUi) -> PageId {
        let id: PageId = match self.pages.iter().position(|slot| slot.is_none()) {
            Some(i) => {
                self.pages[i] = Some(page);
                PageId(i)
            }
            None => {
                self.pages.push(Some(page));
                PageId(self.pages.len() - 1)
            }
        };
        self.order.push(id);
        id
    }

    /// Drops a page for good.
    pub fn remove(&mut self, id: PageId) {
        self.pages[id.0] = None;
        self.order.retain(|other| *other != id);
        self.touched.retain(|(_, other)| *other != id);
        self.was_page_removed = true;
    }

    /// Whether a page was removed since the last call. A host then frees
    /// the pictures no page shows any more.
    pub fn take_freed(&mut self) -> bool {
        std::mem::take(&mut self.was_page_removed)
    }

    /// Marks in `live` every picture a page of the stack can show
    /// (`PageUi::mark_pictures`). A page out of the order counts: it
    /// comes back without a decode.
    pub fn mark_pictures(&self, live: &mut [bool]) {
        for (_, page) in self.iter() {
            page.mark_pictures(live);
        }
    }

    pub fn contains(&self, id: PageId) -> bool {
        self.pages.get(id.0).is_some_and(|slot| slot.is_some())
    }

    /// WARNING: panics for a page that was removed.
    pub fn get(&self, id: PageId) -> &PageUi {
        self.pages[id.0].as_ref().expect("a live page")
    }

    /// WARNING: panics for a page that was removed.
    pub fn get_mut(&mut self, id: PageId) -> &mut PageUi {
        self.pages[id.0].as_mut().expect("a live page")
    }

    /// Page `id` to write into, and every other page to read.
    ///
    /// Needed for a call that hands a page its own `PageUi` and lets it
    /// read another's: a page draws a page it keeps off screen.
    ///
    /// WARNING: panics for a page that was removed.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) fn one_and_others(&mut self, id: PageId) -> (&mut PageUi, OtherPages<'_>) {
        let (before, rest) = self.pages.split_at_mut(id.0);
        let (one, after) = rest.split_first_mut().expect("a live page");
        (one.as_mut().expect("a live page"), OtherPages { before, after })
    }

    /// Page `id` to write into, and the slots of every other page: the
    /// ones with an id under it, then the ones over it.
    ///
    /// Needed for a call that hands a page its own `PageUi` and lets it
    /// call into another page (`Host::with_page`).
    ///
    /// WARNING: panics for a page that was removed.
    pub(crate) fn one_and_other_slots(&mut self, id: PageId) -> (&mut PageUi, &mut [Option<PageUi>], &mut [Option<PageUi>]) {
        let (before, rest) = self.pages.split_at_mut(id.0);
        let (one, after) = rest.split_first_mut().expect("a live page");
        (one.as_mut().expect("a live page"), before, after)
    }

    /// Slot of every page, by page's id.
    ///
    /// Needed for a call that reaches any live page and has no page of
    /// its own (`App`'s calls).
    pub(crate) fn slots_mut(&mut self) -> &mut [Option<PageUi>] {
        &mut self.pages
    }

    /// Adds to `out` the key of every picture page `id` shows this
    /// frame, each once. As `wanted_images`, for one page that is not
    /// in the order: a page kept off screen.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) fn wanted_images_of(&self, id: PageId, out: &mut Vec<ImageKey>) {
        let Some(page) = self.pages[id.0].as_ref() else { return };
        add_drawn_pictures(page, out);
    }

    /// Adds to `out` the key of every picture of a text page `id` shows
    /// this frame (Markdown's `![words](address)`), each once.
    ///
    /// Needed apart from `wanted_images_of`: those pictures come from
    /// the texts' own store (`TextPictures::frame_gpu`), and only a page
    /// with a rich text's picture pays for the walk.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) fn text_pictures_of(&self, id: PageId, out: &mut Vec<ImageKey>) {
        let Some(page) = self.pages[id.0].as_ref() else { return };
        for draw in &page.draws {
            if let Draw::RichText { rich, .. } = draw {
                for line_box in page.page.rich(*rich).boxes() {
                    if line_box.is_picture() && !out.contains(&line_box.image) {
                        out.push(line_box.image);
                    }
                }
            }
        }
    }

    /// Two pages at once.
    ///
    /// WARNING: panics when `a` and `b` are the same page.
    pub fn get2_mut(&mut self, a: PageId, b: PageId) -> (&mut PageUi, &mut PageUi) {
        assert_ne!(a, b);
        let (low, high): (usize, usize) = if a.0 < b.0 { (a.0, b.0) } else { (b.0, a.0) };
        let (left, right) = self.pages.split_at_mut(high);
        let low_page: &mut PageUi = left[low].as_mut().expect("a live page");
        let high_page: &mut PageUi = right[0].as_mut().expect("a live page");
        if a.0 < b.0 { (low_page, high_page) } else { (high_page, low_page) }
    }

    /// Every page of the stack, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (PageId, &PageUi)> {
        self.pages.iter().enumerate().filter_map(|(i, slot)| slot.as_ref().map(|page| (PageId(i), page)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (PageId, &mut PageUi)> {
        self.pages.iter_mut().enumerate().filter_map(|(i, slot)| slot.as_mut().map(|page| (PageId(i), page)))
    }

    /// The first page from slot `from` on with `autorepeat` events of
    /// its Buttons held down, and those events (`Input::take_autorepeats`).
    pub fn next_autorepeats(&mut self, from: usize) -> Option<(PageId, EventList)> {
        for at in from..self.pages.len() {
            let Some(page) = self.pages[at].as_mut() else { continue };
            let events: EventList = page.input.take_autorepeats();
            if !events.is_empty() {
                return Some((PageId(at), events));
            }
        }
        None
    }

    /// The first page at or after place `from` with a Document whose
    /// selection the last layout changed, and the events its `on:select=`
    /// lines hear (`Runtime::take_document_events`).
    ///
    /// Needed by a host that calls a page's code with the events: it asks
    /// page by page, because that code may free a page.
    ///
    /// Returns `None` when no page from there on has one. Allocates
    /// nothing then.
    pub fn next_document_events(&mut self, from: usize) -> Option<(PageId, EventList)> {
        for at in from..self.pages.len() {
            let Some(page) = self.pages[at].as_mut().filter(|page| page.runtime.has_document_events()) else { continue };
            let events: EventList = page.runtime.take_document_events(&page.page);
            if !events.is_empty() {
                return Some((PageId(at), events));
            }
        }
        None
    }

    /// The first page at or after place `from` with a flip of an
    /// arrangement that has landed, and the events its
    /// `on:arrangement_settled=` lines hear
    /// (`Runtime::take_settled_arrangements`).
    ///
    /// Needed by a host that calls a page's code with the events: it
    /// asks page by page, because that code may free a page.
    ///
    /// Returns `None` when no page from there on has one. Allocates
    /// nothing then.
    pub fn next_settled_arrangements(&mut self, from: usize) -> Option<(PageId, EventList)> {
        for at in from..self.pages.len() {
            let Some(page) = self.pages[at].as_mut() else { continue };
            let events: EventList = page.runtime.take_settled_arrangements(&page.page);
            if !events.is_empty() {
                return Some((PageId(at), events));
            }
        }
        None
    }

    /// Lays out again every page that code wrote into since this frame's
    /// `frame`.
    ///
    /// Needed for code that writes after it read the layout (a scroll
    /// position set from the height the layout just gave): its write shows
    /// in this frame's drawing, where the old value would show for one
    /// frame. A page nobody wrote into costs nothing.
    pub fn relayout_dirty(&mut self, size: WholeSizePx, px_per_epx: PxPerEpx, assets: &UiAssets) {
        for (_, page) in self.iter_mut() {
            page.relayout(size, px_per_epx, assets);
        }
    }

    /// Moves `id` in the draw order to just below `above`. A page that is
    /// not in the order joins it there.
    pub fn order_below(&mut self, id: PageId, above: PageId) {
        self.order.retain(|other| *other != id);
        let at: usize = self.order.iter().position(|other| *other == above).unwrap_or(self.order.len());
        self.order.insert(at, id);
    }

    /// Moves `id` to the top of the draw order. A page that is not in the
    /// order joins it there.
    pub fn order_top(&mut self, id: PageId) {
        self.order.retain(|other| *other != id);
        self.order.push(id);
    }

    /// Takes `id` out of the draw order: it is drawn and touched no more,
    /// and stays alive.
    pub fn order_remove(&mut self, id: PageId) {
        self.order.retain(|other| *other != id);
        self.touched.retain(|(_, other)| *other != id);
    }

    pub fn is_ordered(&self, id: PageId) -> bool {
        self.order.contains(&id)
    }

    /// Hands every page's runtime `locale` now. Each page lays out once
    /// for it. A stack that gets a `PagePlatform` at every `frame` needs
    /// no call: the platform carries the language.
    pub fn set_locale(&mut self, locale: Option<Arc<Locale>>) {
        for (_, page) in self.iter_mut() {
            page.runtime.set_locale(locale.clone());
        }
    }

    /// One frame, `dt` seconds after the last: every page takes
    /// `platform`, moves its animations, and lays out again if something
    /// changed. `size` is in device pixels.
    ///
    /// Returns true while something still moves.
    pub fn frame(&mut self, dt: f32, size: WholeSizePx, px_per_epx: PxPerEpx, platform: &PagePlatform, assets: &UiAssets) -> bool {
        let mut is_moving: bool = false;
        for (_, page) in self.iter_mut() {
            is_moving |= page.frame(dt, size, px_per_epx, platform, assets);
        }
        is_moving
    }

    /// Lays out one page now, for a host that reads its rectangles between
    /// two frames.
    pub fn relayout(&mut self, id: PageId, size: WholeSizePx, px_per_epx: PxPerEpx, assets: &UiAssets) {
        self.get_mut(id).relayout(size, px_per_epx, assets);
    }

    /// Calls `f` with the draw commands of each page in draw order, with
    /// the page that owns their texts and with its pose. Allocates
    /// nothing, so a frame goes this way.
    pub fn for_each_draws<'a>(&'a self, f: &mut PageDrawsFn<'_, 'a>) {
        for page in self.order.iter().filter_map(|id| self.pages[id.0].as_ref()) {
            f(page.draws.as_slice(), &page.page, page.pose);
        }
    }

    /// `for_each_draws` for the `above_children` commands of the pages
    /// that have some.
    pub fn for_each_top_draws<'a>(&'a self, f: &mut PageDrawsFn<'_, 'a>) {
        for page in self.order.iter().filter_map(|id| self.pages[id.0].as_ref()).filter(|page| !page.top_draws.is_empty()) {
            f(page.top_draws.as_slice(), &page.page, page.pose);
        }
    }

    /// What `for_each_draws` walks, as a new list, for a test.
    pub fn draws(&self) -> Vec<(&[Draw], &Page, Option<PagePose>)> {
        self.order.iter().filter_map(|id| self.pages[id.0].as_ref()).map(|page| (page.draws.as_slice(), &page.page, page.pose)).collect()
    }

    /// What `for_each_top_draws` walks, as a new list, for a test.
    pub fn top_draws(&self) -> Vec<(&[Draw], &Page, Option<PagePose>)> {
        self.order.iter().filter_map(|id| self.pages[id.0].as_ref()).filter(|page| !page.top_draws.is_empty()).map(|page| (page.top_draws.as_slice(), &page.page, page.pose)).collect()
    }

    /// Adds to `out` the key of every picture the drawn pages show this
    /// frame, each once.
    pub fn wanted_images(&self, out: &mut Vec<ImageKey>) {
        for id in &self.order {
            let Some(page) = self.pages[id.0].as_ref() else { continue };
            add_drawn_pictures(page, out);
        }
    }

    /// How many `loading=lazy` pictures the drawn pages show this frame
    /// whose pixels are not on the GPU yet.
    pub fn lazy_pending(&self, assets: &UiAssets) -> usize {
        let mut seen: Vec<ImageKey> = Vec::new();
        for id in &self.order {
            let Some(page) = self.pages[id.0].as_ref() else { continue };
            for draw in &page.draws {
                if let Draw::Image { image, .. } = draw
                    && assets.images.is_lazy(*image)
                    && assets.images.pending_bytes(*image).is_some()
                    && !seen.contains(image)
                {
                    seen.push(*image);
                }
            }
        }
        seen.len()
    }

    /// The topmost drawn page that would take a press at `at`, in
    /// epx: one with a node that takes input there, or a modal page that
    /// covers the point.
    pub fn pick(&self, at: PointEpx) -> Option<PageId> {
        self.order.iter().rev().copied().find(|id| {
            let page: &PageUi = self.get(*id);
            page.covers(at) && (page.hit(at).is_some() || page.is_modal)
        })
    }

    /// The topmost drawn page that has the keyboard, if any.
    pub fn focused(&self) -> Option<PageId> {
        self.order.iter().rev().copied().find(|id| self.get(*id).input.focused().is_some())
    }

    /// The page and the field that hold the text caret, which is where an
    /// on-screen keyboard types.
    pub fn caret_holder(&self) -> Option<(PageId, NodeId)> {
        self.iter().find_map(|(id, page)| page.runtime.caret.map(|caret| (id, caret.0)))
    }

    /// The page that raised gogo's edit bar (cut, copy, paste) over one of
    /// its fields, and the field.
    pub fn edit_bar_raised(&self) -> Option<(PageId, NodeId)> {
        self.order.iter().rev().find_map(|id| self.get(*id).runtime.edit_bar.map(|field| (*id, field)))
    }

    /// Takes the edit bar down on whichever page raised it.
    pub fn dismiss_edit_bar(&mut self) {
        for (_, page) in self.iter_mut() {
            if page.runtime.edit_bar.take().is_some() {
                page.runtime.dirty = true;
            }
        }
    }

    /// The page that took `finger` when it came down.
    pub fn touched_by(&self, finger: u64) -> Option<PageId> {
        self.touched.iter().find(|(other, _)| *other == finger).map(|(_, page)| *page)
    }

    /// No page has `finger` any more: what it drags is the program's
    /// (`Host::drag_as_pane`).
    pub(crate) fn let_go_of(&mut self, finger: u64) {
        self.touched.retain(|(other, _)| *other != finger);
    }

    /// Hands one sample of a pointer that presses, in epx, to the page
    /// `id`: the one `pick` chose when the pointer came down, or the one
    /// that has held it since. A pointer that presses nothing goes to
    /// `hover`.
    ///
    /// A `Down` of a pointer that page already holds stays with that
    /// page: a second button of the mouse.
    ///
    /// Returns the events the sample caused on that page.
    pub fn pointer_to(&mut self, id: PageId, touch: Touch, px_per_epx: PxPerEpx, assets: &UiAssets) -> EventList {
        let finger: u64 = touch.id;
        if touch.phase == Phase::Down {
            self.touched.retain(|(other, _)| *other != finger);
            self.touched.push((finger, id));
        }
        let measure = assets.page_measure(px_per_epx);
        let can_windows_follow_pointer: bool = self.can_windows_follow_pointer;
        let page: &mut PageUi = self.get_mut(id);
        let touch: Touch = Touch { at: page.to_page(touch.at), ..touch };
        // Here and not when the host says it: a page made later hears it
        // too, and no page is touched before this.
        page.input.set_can_windows_follow_pointer(can_windows_follow_pointer);
        let events: EventList = page.input.touch(&page.page, &mut page.runtime, page.kept.frame(), &measure, touch);
        if matches!(touch.phase, Phase::Up | Phase::Cancel) {
            self.touched.retain(|(other, _)| *other != finger);
        }
        events
    }

    /// `pointer_to` for a sample that says no more than a plain touch
    /// screen does: a finger, or the mouse's primary button (`finger` is
    /// `MOUSE_ID`).
    #[allow(clippy::too_many_arguments)]
    pub fn touch_to(&mut self, id: PageId, phase: Phase, at: PointEpx, t: f64, finger: u64, px_per_epx: PxPerEpx, assets: &UiAssets) -> EventList {
        self.pointer_to(id, plain_touch(phase, at, t, finger), px_per_epx, assets)
    }

    /// Hands a touch to the page it belongs to. A finger that comes down
    /// goes to the topmost page that takes it (`pick`); its later moves
    /// and its lift follow that page.
    ///
    /// A press that no page takes still goes to the page whose field holds
    /// the text caret, so that the field ends its edit. A focused button
    /// does not get it: the press belongs to what is under the pages.
    ///
    /// Returns the page and the events, or `None` when no page took the
    /// touch.
    #[allow(clippy::too_many_arguments)]
    pub fn touch(&mut self, phase: Phase, at: PointEpx, t: f64, finger: u64, px_per_epx: PxPerEpx, assets: &UiAssets) -> Option<(PageId, EventList)> {
        self.pointer(plain_touch(phase, at, t, finger), px_per_epx, assets)
    }

    /// `touch` with the whole sample: tool, buttons, pressure, a pen's
    /// lean, the keys held.
    ///
    /// A `Down` of a pointer that a page already holds goes to that page:
    /// a second button of the mouse is a move of the press it has.
    pub fn pointer(&mut self, touch: Touch, px_per_epx: PxPerEpx, assets: &UiAssets) -> Option<(PageId, EventList)> {
        let held_by: Option<PageId> = self.touched_by(touch.id);
        let id: PageId = if touch.phase == Phase::Down && held_by.is_none() { self.pick(touch.at).or_else(|| self.caret_holder().map(|(id, _)| id)) } else { held_by }?;
        Some((id, self.pointer_to(id, touch, px_per_epx, assets)))
    }

    /// Hands a key to the page that has the keyboard. When no page has
    /// it, Tab goes to the topmost page with a node that can take it, and
    /// any other key goes nowhere.
    ///
    /// Allocates nothing of its own: the events come as the page's
    /// input made them.
    ///
    /// `assets`: the fonts, for Up and Down in a Document that is typed in.
    ///
    /// Returns the page that took the key and its events, or `None` when
    /// no page took it.
    pub fn key(&mut self, key: Key, mods: Mods, assets: &UiAssets) -> Option<(PageId, EventList)> {
        if let Some(id) = self.focused() {
            return Some((id, self.key_to(id, key, mods, assets)));
        }
        if !matches!(key, Key::Tab | Key::TabBack) {
            return None;
        }
        // Topmost first. By place, not by a copy of the order: asking a
        // page writes to the stack.
        for place in (0..self.order.len()).rev() {
            let id: PageId = self.order[place];
            let events: EventList = self.key_to(id, key, mods, assets);
            if self.get(id).input.focused().is_some() || !events.is_empty() {
                return Some((id, events));
            }
        }
        None
    }

    /// Hands a key to the page `id`.
    ///
    /// Returns the events the key caused on that page.
    fn key_to(&mut self, id: PageId, key: Key, mods: Mods, assets: &UiAssets) -> EventList {
        let page: &mut PageUi = self.get_mut(id);
        let measure: PageMeasure<'_> = assets.page_measure(page.laid_out_px_per_epx());
        page.input.key(&mut page.page, &mut page.runtime, page.kept.frame(), &measure, key, mods)
    }

    /// Puts the carets of the page that has the keyboard where its last
    /// presses were (`gogo_ui::Runtime::settle_presses`), before a copy, a
    /// cut, a paste or composed letters.
    pub(crate) fn settle_presses(&mut self, assets: &UiAssets) {
        let Some(id) = self.focused() else { return };
        let page: &mut PageUi = self.get_mut(id);
        if page.runtime.has_presses_to_settle() {
            let measure: PageMeasure<'_> = assets.page_measure(page.laid_out_px_per_epx());
            page.runtime.settle_presses(&mut page.page, &measure);
        }
    }

    /// The mouse moved with no button held: the page `top` shows the node
    /// under the mouse as hovered, and every other page shows none.
    ///
    /// `top` is the topmost page of this stack under the mouse, or `None`
    /// when a page of another stack is above it. A finger never comes
    /// here: a touch does not hover.
    ///
    /// `sample`: place in epx; its phase is not read. `heard` gets the
    /// `on:hover=` events, each with its page: `Over` for the box under
    /// the mouse, `Left` for the box it was over before.
    pub fn hover(&mut self, top: Option<PageId>, sample: Touch, heard: &mut Vec<(PageId, Event)>) {
        for (id, page) in self.iter_mut() {
            let sample: Touch = Touch { at: page.to_page(sample.at), ..sample };
            let events: EventList = if Some(id) == top { page.input.hover_sample(&page.page, &mut page.runtime, page.kept.frame(), sample) } else { page.input.unhover(&page.page, &mut page.runtime) };
            heard.extend(events.into_iter().map(|event| (id, event)));
        }
    }

    /// The cursor the mouse shows over this stack's pages: what the page
    /// it hovers asks for (`gogo_ui::Input::mouse_cursor`: the hand over
    /// a link's words, the resize arrows over a `Splitter`), else the
    /// arrow.
    pub fn mouse_cursor(&self) -> gogo_ui::MouseCursor {
        self.order.iter().map(|id| self.get(*id).input.mouse_cursor()).find(|cursor| *cursor != gogo_ui::MouseCursor::Arrow).unwrap_or_default()
    }

    /// The topmost drawn page under `at`.
    pub fn top_under(&self, at: PointEpx) -> Option<PageId> {
        self.order.iter().rev().copied().find(|id| self.get(*id).covers(at))
    }

    /// The mouse left the window: no page shows a hovered node. `heard`
    /// gets `Left` for the `on:hover=` box it was over.
    pub fn unhover(&mut self, heard: &mut Vec<(PageId, Event)>) {
        for (id, page) in self.iter_mut() {
            let events: EventList = page.input.unhover(&page.page, &mut page.runtime);
            heard.extend(events.into_iter().map(|event| (id, event)));
        }
    }

    /// Mouse wheel turned by `notches` at `at` on the page `id`,
    /// with `mods` held. It goes to a box with `on:wheel=` under the
    /// mouse, else it steps a Slider or a Toggle there.
    ///
    /// Returns the events of what took it.
    pub fn wheel_to(&mut self, id: PageId, at: PointEpx, notches: f32, mods: Mods) -> EventList {
        let page: &mut PageUi = self.get_mut(id);
        let at: PointEpx = page.to_page(at);
        page.input.wheel(&page.page, &mut page.runtime, page.kept.frame(), at, notches, mods)
    }

    /// The text selected on the page that has the keyboard, for a copy.
    pub fn selected_text(&self) -> Option<String> {
        let id: PageId = self.focused()?;
        let page: &PageUi = self.get(id);
        page.input.selected_text(&page.page, &page.runtime)
    }

    /// Deletes the selection on the page that has the keyboard, for a cut.
    ///
    /// Returns that page and the events of the cut, or `None` when no
    /// page has the keyboard.
    pub fn delete_selection(&mut self) -> Option<(PageId, EventList)> {
        let id: PageId = self.focused()?;
        let page: &mut PageUi = self.get_mut(id);
        Some((id, page.input.delete_selection(&mut page.page, &mut page.runtime)))
    }

    /// Pastes `text` into the page that has the keyboard.
    ///
    /// Returns that page and the events of the paste, or `None` when no
    /// page has the keyboard.
    pub fn paste(&mut self, text: &str) -> Option<(PageId, EventList)> {
        let id: PageId = self.focused()?;
        let page: &mut PageUi = self.get_mut(id);
        Some((id, page.input.paste(&mut page.page, &mut page.runtime, text)))
    }

    /// Drops the selection of the Document that has the keyboard, on the
    /// page that has it: the back key takes a selection away before it
    /// goes back.
    ///
    /// Returns whether there was one to drop.
    pub fn drop_selection(&mut self) -> bool {
        let Some(id) = self.focused() else { return false };
        let page: &mut PageUi = self.get_mut(id);
        page.input.drop_selection(&page.page, &mut page.runtime)
    }

    /// Puts back what a pointer drags on any page (`Input::cancel_drag`).
    ///
    /// Returns whether something was dragged.
    pub(crate) fn cancel_drag(&mut self) -> bool {
        self.touched.iter().map(|(_, id)| *id).collect::<Vec<PageId>>().into_iter().any(|id| {
            let page: &mut PageUi = self.get_mut(id);
            page.input.cancel_drag(&mut page.runtime)
        })
    }

    /// Selects all the text of the field that has the keyboard.
    pub fn select_all_focused(&mut self) {
        if let Some(id) = self.focused() {
            self.get_mut(id).select_all();
        }
    }

    /// Switches every page that declares the arrangement `name` to it.
    ///
    /// Returns whether any page declares it.
    pub fn go(&mut self, name: &str) -> bool {
        let mut has_any: bool = false;
        for (_, page) in self.iter_mut() {
            if let Some(i) = page.page.arrangements.iter().position(|arrangement| page.page.str(*arrangement) == name) {
                page.runtime.go_id(ArrangementId::from_index(i));
                has_any = true;
            }
        }
        has_any
    }
}

/// `rect` with each edge moved to the nearest whole device pixel at
/// `px_per_epx`.
///
/// Needed for the rectangle a page is laid out in when it is not the
/// whole window (a child page's box, the box of `backdrop in=`): a page
/// that shows a picture pixel for pixel is blurred at a fraction of a
/// pixel. Edges are moved, not sizes: two boxes that share an edge
/// still share it, with no gap and no overlap.
pub(crate) fn whole_px(rect: RectEpx, px_per_epx: PxPerEpx) -> RectEpx {
    let left: Epx = (rect.x * px_per_epx).round() / px_per_epx;
    let top: Epx = (rect.y * px_per_epx).round() / px_per_epx;
    let right: Epx = ((rect.x + rect.w) * px_per_epx).round() / px_per_epx;
    let bottom: Epx = ((rect.y + rect.h) * px_per_epx).round() / px_per_epx;
    RectEpx { x: left, y: top, w: right - left, h: bottom - top }
}

/// A sample that says no more than a plain touch screen does: a finger,
/// or the mouse with its primary button (`finger` is `MOUSE_ID`).
pub(crate) fn plain_touch(phase: Phase, at: PointEpx, t: f64, finger: u64) -> Touch {
    if finger == MOUSE_ID { Touch::mouse(phase, at, t, Buttons::PRIMARY) } else { Touch { phase, at, t, id: finger, ..Touch::PLAIN } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gogo_ui::prop;

    /// A phone's page in a box half its height shows at half its size, in
    /// the box's middle; a page smaller than its box shows at its size; a
    /// point of the window and a point of the page map one onto the other.
    ///
    /// Needed so a press lands on the box drawn under it.
    #[test]
    fn a_page_of_its_own_size_fits_its_box() {
        let phone: SizeEpx = SizeEpx::new(400.0, 800.0);
        let fit: PageFit = PageFit::of(phone, RectEpx::new(100.0, 50.0, 600.0, 400.0), 1.0);
        assert_eq!(fit, PageFit { origin: PointEpx::new(100.0, 50.0), scale: 0.5, offset: PointEpx::new(200.0, 0.0) });
        let corner: PointEpx = fit.to_window(PointEpx::new(100.0 + 400.0, 50.0 + 800.0));
        assert_eq!(corner, PointEpx::new(100.0 + 200.0 + 200.0, 50.0 + 400.0), "the page's far corner where the box shows it");
        assert_eq!(fit.to_page(corner), PointEpx::new(500.0, 850.0));
        let small: PageFit = PageFit::of(SizeEpx::new(100.0, 100.0), RectEpx::new(0.0, 0.0, 300.0, 200.0), 1.0);
        assert_eq!((small.scale, small.offset), (1.0, PointEpx::new(100.0, 50.0)), "never larger than it is");
    }

    /// A page with two Images whose pictures its code writes.
    const TWO_IMAGES: &str = "View root {\n    Image first width=10, height=10\n    Image second width=10, height=10\n}\n";

    /// A page's layout says `PICTURE_LET_GO` when its code no longer
    /// writes a `release=unused` picture it wrote at its layout before,
    /// and only then: not for a first write, not for a picture another
    /// Image of the page still shows, never for a picture without
    /// `release=unused` (a sprite swapped at every frame).
    ///
    /// Needed because a sticker sheet left on the GPU after a switch of
    /// category stays there for the whole run, and a look for pictures
    /// to free at every sprite swap reads every live page's pictures.
    #[test]
    fn a_layout_says_when_a_pages_code_no_longer_writes_a_releasable_picture() {
        let keys: Images = Images::from_names(["res://sheet_a.png", "res://sheet_b.png", "res://sprite_1.png", "res://sprite_2.png"]);
        let [sheet_a, sheet_b, sprite_1, sprite_2]: [ImageKey; 4] = [0, 1, 2, 3].map(ImageKey::from_index);
        let mut table: ImageTable = ImageTable::from_keys(keys);
        table.set_release_unused(&[sheet_a, sheet_b]);
        let assets: UiAssets = UiAssets::new(TextEngine::without_fonts(), table);
        let compiled = gogo_ui::compile(TWO_IMAGES, &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        let mut page: PageUi = PageUi::new(compiled.page);
        let (first, second): (NodeId, NodeId) = (page.page.find("first").expect("first"), page.page.find("second").expect("second"));
        let write_then_lay_out = |page: &mut PageUi, node: NodeId, picture: ImageKey| -> bool {
            page.runtime.set_prop(node, prop::SOURCE, picture);
            page.relayout(WholeSizePx::new(100, 100), PxPerEpx(1.0), &assets);
            assets.take_layout_news() & PICTURE_LET_GO != 0
        };

        assert!(!write_then_lay_out(&mut page, first, sheet_a), "a first write lets nothing go");
        assert!(!write_then_lay_out(&mut page, second, sheet_a), "a second Image showing the same sheet");
        assert!(!write_then_lay_out(&mut page, first, sheet_b), "the second Image still shows sheet A");
        assert!(write_then_lay_out(&mut page, second, sheet_b), "sheet A is written nowhere any more");
        assert!(!write_then_lay_out(&mut page, first, sheet_b), "the same picture again");
        assert!(!write_then_lay_out(&mut page, first, sprite_1), "the second Image still shows sheet B");
        assert!(write_then_lay_out(&mut page, second, sprite_1), "sheet B goes when the last Image showing it changes");
        for _ in 0..3 {
            assert!(!write_then_lay_out(&mut page, first, sprite_2) && !write_then_lay_out(&mut page, first, sprite_1), "a sprite swap lets nothing go");
        }
        page.relayout(WholeSizePx::new(200, 100), PxPerEpx(1.0), &assets);
        assert_eq!(assets.take_layout_news() & PICTURE_LET_GO, 0, "a layout for a new size with nothing written lets nothing go");
    }

    /// A Label's Markdown shows the build's picture at the page's first
    /// layout, found by its address through the page's measure; a file's
    /// picture shows its words until it lands, then itself once the page
    /// is laid out again.
    ///
    /// Red when a page's layout does not ask the program's pictures, or a
    /// picture that landed never shows.
    #[cfg(feature = "gpu")]
    #[test]
    fn a_pages_markdown_finds_its_pictures_through_the_program() {
        let keys: Images = Images::from_names(["res://map.png"]);
        let map: ImageKey = ImageKey::from_index(0);
        let mut assets: UiAssets = UiAssets::new(TextEngine::without_fonts(), ImageTable::new(keys, vec![None], vec![false], vec![Some(WholeSizePx::new(30, 20))]));
        let compiled = gogo_ui::compile("View root {\n    Label notes wrap=true\n}\n", &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        let mut page: PageUi = PageUi::new(compiled.page);
        let notes: NodeId = page.page.find("notes").expect("notes");
        let boxes = |page: &PageUi| -> (String, Vec<(ImageKey, gogo_ui::SizeEpx)>) {
            let rich: gogo_ui::RichStr<'_> = page.runtime.rich_of(&page.page, notes).expect("a rich text");
            (rich.text().to_string(), rich.boxes().iter().map(|line_box| (line_box.image, line_box.size)).collect())
        };
        page.set_markdown(notes, "A ![map](res://map.png).");
        page.relayout(WholeSizePx::new(400, 300), PxPerEpx(1.0), &assets);
        assert_eq!(boxes(&page), ("A \u{FFFC}.".to_string(), vec![(map, gogo_ui::SizeEpx::new(30.0, 20.0))]));

        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_page_pictures_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        let mut png: Vec<u8> = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 4, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().expect("a png header").write_image_data(&[0; 32]).expect("the pixels");
        }
        std::fs::write(folder.join("lake.png"), png).expect("the picture's file");
        page.set_markdown_in(notes, "Our ![lake](lake.png).", &folder);
        page.relayout(WholeSizePx::new(400, 300), PxPerEpx(1.0), &assets);
        assert_eq!(boxes(&page).0, "Our lake.", "its words while it loads");
        let deadline: std::time::Instant = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !assets.text_pictures.take_landed(&mut assets.images) {
            assert!(std::time::Instant::now() < deadline, "the picture never landed");
            std::thread::yield_now();
        }
        assert!(page.runtime.is_picture_loading(&page.page), "the program lays this page out again");
        page.runtime.dirty = true;
        page.relayout(WholeSizePx::new(400, 300), PxPerEpx(1.0), &assets);
        let (words, pictures) = boxes(&page);
        assert_eq!((words.as_str(), pictures.len()), ("Our \u{FFFC}.", 1));
        assert_eq!(pictures[0].1, gogo_ui::SizeEpx::new(4.0, 2.0));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
