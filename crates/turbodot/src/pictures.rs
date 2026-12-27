//! Pictures a program's pages name: their sizes when the program starts,
//! their pixels when a page first draws them.
//!
//! - The build puts every picture a page names into the program
//!   (`res://assets/x.png`), so no file is read while it runs.
//! - [`image_table`] reads each picture's header at start. Pages lay out
//!   at their pictures' sizes before a pixel is decoded, with no GPU.
//! - [`PictureLoader`] (cargo feature `gpu`) decodes and uploads a
//!   picture in the first frame a page draws it. A picture every line
//!   marks `loading=lazy` is decoded on a thread of its own and shows a
//!   frame or more later, so a page full of them holds no frame: a
//!   frame uploads decoded ones for a few ms, and only ones it draws.
//! - A picture every line marks `release=unused` leaves the GPU once no
//!   live page names it, and is decoded again at its next show.
//!
//! Decodes png and jpeg. Cargo features `webp` and `bmp` add those.
//!
//! A picture made of outlines (an SVG, imported at the build) is not
//! decoded: the text engine draws it into its color atlas at the size a
//! page shows it (`gogo_text::TextEngine::outline_quad`).

use gogo_ui::outlines::Outlines;
use gogo_ui::prop::{Loading, PropValue};
use gogo_ui::reload::{BuildTables, BuiltPage};
use gogo_ui::{ImageKey, Images, Kind, PropKey, Value, WholeSizePx};

use crate::pages::{ImageTable, PictureFile};

/// Draws the pixels of a picture made of outlines at a size: what a tool
/// that shows an SVG as a picture of its own uses (Storvald, an SVG
/// opened as a file). Pages draw outlines through the text engine, sized
/// to their boxes.
pub use gogo_text::OutlineDrawer;
pub use gogo_ui::PictureLook;

/// Picture table of a program at its start: every picture the build
/// holds, with its file bytes still to decode, its size read from the
/// file's header and whether it loads late. `release_unused`: the build's
/// `RELEASE_UNUSED`.
///
/// Needed so a page lays out at its pictures' sizes in its first frame:
/// without the sizes an Image with no written size is 0 wide until its
/// pixels are decoded, and the page jumps when they are.
pub fn image_table(tables: &'static BuildTables<'static>, release_unused: &[ImageKey]) -> ImageTable {
    let keys: Images = Images::from_names(tables.images.iter().map(|(name, _)| *name));
    let is_lazy: Vec<bool> = lazy_pictures(&keys, tables.pages);
    let mut pending: Vec<Option<PictureFile>> = Vec::with_capacity(tables.images.len());
    let mut sizes: Vec<Option<WholeSizePx>> = Vec::with_capacity(tables.images.len());
    for (_, bytes) in tables.images {
        sizes.push(bytes.and_then(picture_size));
        pending.push(bytes.map(PictureFile::Built));
    }
    // `ImageTable::new` leaves outlines out of what waits to decode.
    let mut table: ImageTable = ImageTable::new(keys, pending, is_lazy, sizes);
    table.set_release_unused(release_unused);
    table
}

/// Width and height of a picture from its file's header alone: no pixel
/// is decoded.
///
/// Returns `None` for a file that is no picture this build can decode.
pub fn picture_size(bytes: &[u8]) -> Option<WholeSizePx> {
    if let Some(size) = gogo_ui::atlas::picture_size(bytes) {
        return Some(size);
    }
    if Outlines::is_outlines(bytes) {
        // Its own size may have a fraction (an SVG's `width="16.5"`): the
        // nearest whole pixels, one at least.
        let [w, h] = Outlines::size_of(bytes).ok()?;
        return Some(WholeSizePx { w: (w.round() as u32).max(1), h: (h.round() as u32).max(1) });
    }
    other_format_size(bytes)
}

/// The pixels of a picture's file, as `PageUi::set_picture` takes them:
/// the size, then four bytes a pixel (R G B A). A picture of more than 8
/// million pixels, or 4,096 on a side, comes smaller, its shape kept; one
/// of more than 100 million is refused before it is decoded.
///
/// Needed to show a picture the program was not built with: a file the
/// user opens.
///
/// WARNING: decodes where it is called, tens of milliseconds for a photo:
/// call it on a thread.
///
/// Returns why the file does not decode: no picture, or one in a format
/// this build does not read (png and jpeg; `webp` and `bmp` with the cargo
/// feature of that name).
#[cfg(feature = "gpu")]
pub fn decode_picture(file: &[u8]) -> Result<(WholeSizePx, Vec<u8>), String> {
    crate::text_pictures::decode(file)
}

/// Size of a picture in a format gogo's own header reader does not know
/// (it reads png and jpeg).
#[cfg(any(feature = "webp", feature = "bmp"))]
fn other_format_size(bytes: &[u8]) -> Option<WholeSizePx> {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok().map(|(w, h)| WholeSizePx { w, h })
}

#[cfg(not(any(feature = "webp", feature = "bmp")))]
fn other_format_size(_bytes: &[u8]) -> Option<WholeSizePx> {
    None
}

/// By `ImageKey`: true when every Image line that names the picture marks
/// it `loading=lazy`. An atlas slice counts for its whole picture: the
/// picture is what decodes.
///
/// Needed because a picture one page shows at once is wanted at that
/// page's first frame: one line without the mark makes it load at once
/// everywhere.
///
/// Reads the built pages' tables in place: nothing is copied.
pub(crate) fn lazy_pictures(images: &Images, pages: &[BuiltPage<'_>]) -> Vec<bool> {
    let mut is_lazy: Vec<bool> = vec![false; images.len()];
    let mut is_shown_at_once: Vec<bool> = vec![false; images.len()];
    let lazy: Value = Loading::Lazy.into_value();
    for built in pages {
        let page = built.page;
        for node in page.nodes {
            if node.kind != Kind::Image {
                continue;
            }
            let props = &page.props[node.props.0 as usize..(node.props.0 + node.props.1) as usize];
            let source: Option<ImageKey> = props.iter().find_map(|p| match (p.key, p.value) {
                (PropKey::Source, Value::VImage(key)) => {
                    let picture: ImageKey = if key.is_slice() { page.slices.get(key.slice_index()).map_or(key, |slice| slice.picture) } else { key };
                    (picture.index() < images.len()).then_some(picture)
                }
                _ => None,
            });
            let Some(source) = source else { continue };
            let says_lazy: bool = props.iter().any(|p| p.key == PropKey::Loading && p.value == lazy);
            if says_lazy {
                is_lazy[source.index()] = true;
            } else {
                is_shown_at_once[source.index()] = true;
            }
        }
    }
    for (lazy, at_once) in is_lazy.iter_mut().zip(&is_shown_at_once) {
        *lazy = *lazy && !*at_once;
    }
    is_lazy
}

#[cfg(feature = "gpu")]
pub use loader::{LazyPictures, PictureLoader};

#[cfg(feature = "gpu")]
mod loader {
    use std::collections::VecDeque;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::{Duration, Instant};

    use gogo_ui::{ImageKey, WholeSizePx};
    use gogo_wgpu::UiRenderer;

    use crate::pages::{ImageTable, PictureFile};

    /// A decoded picture: width, height, then straight-alpha sRGB bytes,
    /// four per pixel (R, G, B, A), row by row.
    type Decoded = (u32, u32, Vec<u8>);

    /// Decodes a picture file to pixels. `name` is for the warning.
    ///
    /// Returns `None`, after a warning in the log, for a file that does
    /// not decode.
    fn decode(name: &str, bytes: &[u8]) -> Option<Decoded> {
        match image::load_from_memory(bytes) {
            Ok(picture) => {
                let rgba = picture.to_rgba8();
                Some((rgba.width(), rgba.height(), rgba.into_raw()))
            }
            Err(e) => {
                log::warn!("TURBODOT_PICTURE {name}: {e}");
                None
            }
        }
    }

    /// What a frame does with a picture marked `loading=lazy`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum LazyPictures {
        /// Sends it to the decode thread: it shows a frame or more later.
        /// A window's frames.
        OnThread,
        /// Decodes it in this frame, like any other picture. For a frame
        /// that must show everything: a picture of the pages for a test.
        Now,
    }

    /// Decodes and uploads the pictures a program's pages draw, and frees
    /// the ones no page shows any more. One per renderer.
    #[derive(Default)]
    pub struct PictureLoader {
        /// Pictures this frame's draw commands name. Kept between frames
        /// for its memory.
        wanted: Vec<ImageKey>,
        lazy_decoder: LazyDecoder,
        /// Pictures the decode thread finished that are not uploaded
        /// yet, oldest first.
        ///
        /// Needed because a decoded picture waits for a frame that
        /// draws it, or for a piece of warming (`upload_decoded`).
        decoded: VecDeque<Landed>,
        /// Last frame left a decoded picture its draw commands name:
        /// its time for late pictures ran out.
        is_drawn_picture_left: bool,
        /// By key index: a live page names the picture. Kept for its
        /// memory.
        live: Vec<bool>,
        /// Pictures the last `release_unshown` freed. Kept for its memory.
        freed: Vec<ImageKey>,
    }

    impl PictureLoader {
        /// Decodes and uploads the pictures this frame's draw commands
        /// name that the renderer does not have yet. `add_wanted` adds
        /// the keys those commands name (`PageStack::wanted_images`).
        /// Call it before the renderer prepares the pages.
        ///
        /// Needed because the renderer draws nothing for a picture it
        /// does not have: without this call an Image shows as an empty
        /// place.
        ///
        /// A lazy picture sent to the thread stays "to decode" until its
        /// pixels are uploaded here, in a later frame. Decoded lazy
        /// pictures are uploaded for `LATE_PICTURES_TIME_PER_FRAME`, one
        /// at least, then decoded pictures of a load group that loads
        /// while that time lasts; the others come in next frames. Any
        /// other decoded picture these commands do not name is left for
        /// a piece of warming (`upload_decoded`): a page made ahead costs
        /// no frame its pictures.
        ///
        /// Returns how many pictures it uploaded.
        pub fn upload_for_draws(&mut self, images: &mut ImageTable, renderer: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, lazy: LazyPictures, add_wanted: impl FnOnce(&mut Vec<ImageKey>)) -> usize {
            // A frame that shows everything waits for no later frame.
            let until: Option<Instant> = (lazy == LazyPictures::OnThread).then(|| Instant::now() + LATE_PICTURES_TIME_PER_FRAME);
            self.upload_for_draws_until(images, renderer, device, queue, lazy, until, add_wanted)
        }

        /// `upload_for_draws`, with the time decoded lazy pictures are
        /// uploaded until. `None`: all of them.
        #[allow(clippy::too_many_arguments)]
        fn upload_for_draws_until(&mut self, images: &mut ImageTable, renderer: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, lazy: LazyPictures, until: Option<Instant>, add_wanted: impl FnOnce(&mut Vec<ImageKey>)) -> usize {
            self.is_drawn_picture_left = false;
            if images.pending_count() == 0 {
                return 0;
            }
            self.take_decoded();
            self.wanted.clear();
            add_wanted(&mut self.wanted);
            let mut uploaded: usize = 0;
            // Decoded pictures these commands name, oldest first.
            let mut at: usize = 0;
            while at < self.decoded.len() {
                if !self.wanted.contains(&self.decoded[at].key) {
                    at += 1;
                    continue;
                }
                if uploaded != 0 && until.is_some_and(|until| Instant::now() >= until) {
                    self.is_drawn_picture_left = true;
                    break;
                }
                let Some(landed) = self.decoded.remove(at) else { break };
                uploaded += upload_one(images, renderer, device, queue, landed);
            }
            for i in 0..self.wanted.len() {
                let key: ImageKey = self.wanted[i];
                let Some(file) = images.pending_file(key).cloned() else { continue };
                if lazy == LazyPictures::OnThread && images.is_lazy(key) {
                    // Sent once; uploaded above, once it is decoded.
                    let is_sent_now: bool = self.lazy_decoder.request(key, file);
                    if is_sent_now {
                        warn_if_group_not_asked(images, key);
                    }
                    continue;
                }
                // Wanted in this frame. Decoded ahead and left above
                // (time ran out): uploaded now, no second decode.
                if let Some(landed) = self.decoded.iter().position(|landed| landed.key == key).and_then(|at| self.decoded.remove(at)) {
                    uploaded += upload_one(images, renderer, device, queue, landed);
                    continue;
                }
                images.take_pending(key);
                warn_if_group_not_asked(images, key);
                let start: Instant = Instant::now();
                let Some((width, height, rgba)) = decode(images.name(key), &file) else { continue };
                images.upload_image(renderer, device, queue, key, &rgba, WholeSizePx::new(width, height));
                log::info!("TURBODOT_PICTURE {} {width}x{height} decoded in {} ms", images.name(key), start.elapsed().as_millis());
                uploaded += 1;
            }
            // Decoded pictures of a load group that loads, oldest first,
            // while this frame's time for late pictures lasts: a level's
            // art that lands holds no frame.
            let mut at: usize = 0;
            while at < self.decoded.len() {
                if !images.groups.is_of_loading_group(self.decoded[at].key) {
                    at += 1;
                    continue;
                }
                if uploaded != 0 && until.is_some_and(|until| Instant::now() >= until) {
                    break;
                }
                let Some(landed) = self.decoded.remove(at) else { break };
                uploaded += upload_one(images, renderer, device, queue, landed);
            }
            uploaded
        }

        /// Sends the decode thread each picture of a load group a page
        /// asked for (`Assets::load_group`) since the last call. No decode
        /// and no upload on caller's thread: frames upload them
        /// (`upload_for_draws`), a few at a frame.
        pub fn request_load_groups(&mut self, images: &mut ImageTable) {
            if !images.groups.take_request_due() {
                return;
            }
            let images: &ImageTable = images;
            self.request_ahead(images, |wanted| images.groups.loading_pictures(wanted));
        }

        /// Moves what the decode thread finished since last call to the
        /// pictures that wait for their upload (`decoded`). Never waits.
        fn take_decoded(&mut self) {
            self.lazy_decoder.take_decoded(&mut self.decoded);
        }

        /// Uploads pictures the decode thread finished, oldest first,
        /// until `until`: one at least, whichever page names it.
        ///
        /// Needed for the pictures of pages made ahead of their first
        /// showing: no frame draws them, so no frame uploads them
        /// (`upload_for_draws`). A loop that waits for the user calls
        /// it between waits, a piece of warming at a time
        /// (`Program::warm_piece`): a touch that comes meanwhile waits
        /// for one piece.
        ///
        /// Returns how many it uploaded.
        pub fn upload_decoded(&mut self, images: &mut ImageTable, renderer: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, until: Instant) -> usize {
            self.take_decoded();
            let mut uploaded: usize = 0;
            while let Some(landed) = self.decoded.pop_front() {
                uploaded += upload_one(images, renderer, device, queue, landed);
                if uploaded != 0 && Instant::now() >= until {
                    break;
                }
            }
            uploaded
        }

        /// Lets every picture go to the decode thread again.
        ///
        /// Needed for a renderer that was made new
        /// (`ImageTable::forget_uploads`): a picture sent before is to
        /// upload again, and one still marked as sent would never be sent,
        /// so a load group that waits for it would never be loaded.
        pub fn forget_requests(&mut self) {
            self.lazy_decoder.is_requested.clear();
        }

        /// Forgets what was decoded for `keys`, whose files are other ones now
        /// (`UiAssets::take_build`).
        #[cfg(feature = "live")]
        pub(crate) fn forget(&mut self, keys: &[ImageKey]) {
            for key in keys {
                self.lazy_decoder.forget(*key);
            }
            self.decoded.retain(|landed| !keys.contains(&landed.key));
        }

        /// True while a decoded picture waits for `upload_decoded`.
        pub fn has_decoded(&self) -> bool {
            !self.decoded.is_empty()
        }

        /// Sends the decode thread every picture `add_wanted` names
        /// that the renderer does not have, also one no line marks
        /// `loading=lazy`. No decode and no upload on caller's thread.
        ///
        /// Needed for a page made ahead of its first showing
        /// (`Page::HINT_PRELOAD`): its first frame then decodes
        /// nothing. Called between frames, again and again until it
        /// returns false, with `upload_decoded` before it: each call is
        /// short.
        ///
        /// Returns whether a picture `add_wanted` named is still to
        /// come: on the thread, or decoded and not uploaded.
        pub fn request_ahead(&mut self, images: &ImageTable, add_wanted: impl FnOnce(&mut Vec<ImageKey>)) -> bool {
            if images.pending_count() == 0 {
                return false;
            }
            self.wanted.clear();
            add_wanted(&mut self.wanted);
            let mut is_one_to_come: bool = false;
            for i in 0..self.wanted.len() {
                let key: ImageKey = self.wanted[i];
                let Some(file) = images.pending_file(key).cloned() else { continue };
                // Sent once; a later `upload_decoded` uploads it.
                self.lazy_decoder.request(key, file);
                is_one_to_come = true;
            }
            is_one_to_come
        }

        /// Frees the GPU copy of every `release=unused` picture no live
        /// page names. `mark_live` marks, by key index, the pictures live
        /// pages name (`PageStack::mark_pictures`).
        ///
        /// Call it after a page was freed, not every frame: `mark_live`
        /// reads every live page's pictures.
        ///
        /// Returns how many pictures it freed.
        pub fn release_unshown(&mut self, images: &mut ImageTable, renderer: &mut UiRenderer, device: &wgpu::Device, mark_live: impl FnOnce(&mut [bool])) -> usize {
            self.live.clear();
            self.live.resize(images.len(), false);
            mark_live(&mut self.live);
            self.freed.clear();
            images.release_unmarked(renderer, device, &self.live, &mut self.freed);
            let mut bytes: u64 = 0;
            for key in &self.freed {
                // Its next show sends it to the thread again.
                self.lazy_decoder.forget(*key);
                bytes += images.size(*key).map_or(0, |size| size.w as u64 * size.h as u64 * 4);
            }
            if !self.freed.is_empty() {
                log::info!("TURBODOT_PICTURE freed {} pictures no page shows ({:.1} MB)", self.freed.len(), bytes as f64 / (1024.0 * 1024.0));
            }
            self.freed.len()
        }

        /// True while pictures are out on the decode thread, or last
        /// frame left a decoded one that its draw commands name.
        ///
        /// Needed by a loop that sleeps while nothing moves: it must keep
        /// drawing frames until they are uploaded, or they show only at
        /// the next touch.
        pub fn is_loading(&self) -> bool {
            self.lazy_decoder.is_decoding() || self.is_drawn_picture_left
        }
    }

    /// Says in the log that `key` shows before a page asked for its load
    /// group: it loads as its `loading` says, in the frame or late.
    ///
    /// Needed because a level's art shown before its group was asked for
    /// works, a frame slower or a picture late: only the log tells the
    /// game's maker that a `load_group` call is missing.
    fn warn_if_group_not_asked(images: &ImageTable, key: ImageKey) {
        if images.groups.is_of_group_not_asked(key) {
            let group: &str = images.groups.group_of(key).map_or("?", |group| images.groups.name(group));
            let how: &str = if images.is_lazy(key) { "late, on a thread" } else { "in this frame" };
            log::warn!("TURBODOT_PICTURE {} shows before a page asked for its load group `{group}`: it loads {how}", images.name(key));
        }
    }

    /// How long a frame uploads decoded lazy pictures its draw commands
    /// name: one at least, the others in next frames.
    ///
    /// Needed so a page full of lazy pictures holds no frame: on a
    /// OnePlus A0001 one upload is about 1 ms, and a frame that
    /// uploaded all that were decoded (10 to 16, once 50) took 25 to
    /// 55 ms, once 317.
    const LATE_PICTURES_TIME_PER_FRAME: Duration = Duration::from_millis(4);

    /// Uploads one decoded picture, unless it was uploaded meanwhile
    /// (a frame that wanted it at once decoded it itself) or did not
    /// decode.
    ///
    /// Returns how many it uploaded: 1 or 0.
    fn upload_one(images: &mut ImageTable, renderer: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, landed: Landed) -> usize {
        let Some(_) = images.take_pending(landed.key) else { return 0 };
        let Some((width, height, rgba)) = landed.pixels else { return 0 };
        let upload_start: Instant = Instant::now();
        images.upload_image(renderer, device, queue, landed.key, &rgba, WholeSizePx::new(width, height));
        log::info!(
            "TURBODOT_PICTURE lazy {} {width}x{height} decoded in {} ms on the decode thread, uploaded in {:.1} ms, {} ms after the request",
            images.name(landed.key),
            landed.decode_ms,
            upload_start.elapsed().as_secs_f64() * 1000.0,
            landed.sent_at.elapsed().as_millis()
        );
        1
    }

    /// One picture to decode: its key and its file bytes.
    struct Request {
        key: ImageKey,
        file: PictureFile,
        sent_at: Instant,
    }

    /// One picture back from the thread. `pixels` is `None` for a file
    /// that did not decode.
    struct Landed {
        key: ImageKey,
        pixels: Option<Decoded>,
        /// How long the decode itself took on the thread.
        decode_ms: u128,
        /// When the frame asked for it.
        sent_at: Instant,
    }

    /// Decode thread for `loading=lazy` pictures, with its two channels.
    /// First request starts the thread.
    ///
    /// Needed because a page can name many lazy pictures: decoding them
    /// all in the frame that first drew the page froze a slow phone for
    /// most of that frame.
    #[derive(Default)]
    struct LazyDecoder {
        worker: Option<(Sender<Request>, Receiver<Landed>)>,
        /// By key index: sent already (on the thread or landed), so a
        /// picture named every frame is sent once.
        is_requested: Vec<bool>,
        in_flight: usize,
    }

    impl LazyDecoder {
        /// Sends `key` to the thread, unless it went already.
        ///
        /// Returns true when it sent `key` now, false when it was sent
        /// before.
        fn request(&mut self, key: ImageKey, file: PictureFile) -> bool {
            let index: usize = key.index();
            if self.is_requested.get(index).copied().unwrap_or(false) {
                return false;
            }
            if self.is_requested.len() <= index {
                self.is_requested.resize(index + 1, false);
            }
            self.is_requested[index] = true;
            let (sender, _) = self.worker.get_or_insert_with(spawn_worker);
            if sender.send(Request { key, file, sent_at: Instant::now() }).is_ok() {
                self.in_flight += 1;
            }
            true
        }

        /// Lets `key` be sent again: its picture was freed after it
        /// landed, and its next show decodes it anew.
        fn forget(&mut self, key: ImageKey) {
            if let Some(is_requested) = self.is_requested.get_mut(key.index()) {
                *is_requested = false;
            }
        }

        /// Adds every picture decoded since last call to `out`, in the
        /// order they were asked for. Never waits.
        fn take_decoded(&mut self, out: &mut VecDeque<Landed>) {
            let Some((_, receiver)) = &self.worker else { return };
            let before: usize = out.len();
            out.extend(receiver.try_iter());
            self.in_flight -= out.len() - before;
        }

        fn is_decoding(&self) -> bool {
            self.in_flight > 0
        }
    }

    fn spawn_worker() -> (Sender<Request>, Receiver<Landed>) {
        let (request_sender, request_receiver) = mpsc::channel::<Request>();
        let (landed_sender, landed_receiver) = mpsc::channel::<Landed>();
        std::thread::Builder::new()
            .name("turbodot-lazy-pictures".to_string())
            .spawn(move || {
                for request in request_receiver {
                    let start: Instant = Instant::now();
                    let pixels: Option<Decoded> = decode("a lazy picture", &request.file);
                    let landed: Landed = Landed { key: request.key, pixels, decode_ms: start.elapsed().as_millis(), sent_at: request.sent_at };
                    if landed_sender.send(landed).is_err() {
                        return; // the program is gone
                    }
                }
            })
            .expect("start the thread that decodes lazy pictures");
        (request_sender, landed_receiver)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A 2x2 png, encoded here.
        fn png_bytes() -> &'static [u8] {
            let mut bytes: Vec<u8> = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut bytes, 2, 2);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder.write_header().expect("a png header");
                writer.write_image_data(&[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 9]).expect("the pixels");
            }
            Box::leak(bytes.into_boxed_slice())
        }

        /// Waits (test only) until `count` pictures have landed, 5 s cap.
        fn take_all(decoder: &mut LazyDecoder, count: usize) -> VecDeque<Landed> {
            let deadline: Instant = Instant::now() + Duration::from_secs(5);
            let mut all: VecDeque<Landed> = VecDeque::new();
            while all.len() < count && Instant::now() < deadline {
                decoder.take_decoded(&mut all);
                std::thread::yield_now();
            }
            all
        }

        /// What the decode thread finished since last call.
        fn take_now(decoder: &mut LazyDecoder) -> VecDeque<Landed> {
            let mut all: VecDeque<Landed> = VecDeque::new();
            decoder.take_decoded(&mut all);
            all
        }

        /// Picture named every frame is sent once, comes back decoded in
        /// the order asked, and `is_decoding` stays true until it is
        /// taken: what a loop that sleeps reads.
        #[test]
        fn a_lazy_picture_is_sent_once_and_decoding_lasts_until_it_lands() {
            let mut decoder: LazyDecoder = LazyDecoder::default();
            assert!(!decoder.is_decoding(), "nothing sent yet");
            assert!(take_now(&mut decoder).is_empty(), "no thread before the first request");
            let (first, second): (ImageKey, ImageKey) = (ImageKey::from_index(3), ImageKey::from_index(7));
            let file: &'static [u8] = png_bytes();
            for _frame in 0..3 {
                decoder.request(first, PictureFile::Built(file));
                decoder.request(second, PictureFile::Built(file));
            }
            assert!(decoder.is_decoding(), "two pictures on the thread");
            let landed: VecDeque<Landed> = take_all(&mut decoder, 2);
            assert_eq!(landed.len(), 2, "each picture decoded once, however many frames named it");
            assert_eq!((landed[0].key, landed[1].key), (first, second), "the order they were asked in");
            let (width, height, rgba) = landed[1].pixels.as_ref().expect("the png decodes");
            assert_eq!((*width, *height, &rgba[..8]), (2, 2, &[255, 0, 0, 255, 0, 255, 0, 255][..]));
            assert!(!decoder.is_decoding(), "both taken");
            std::thread::sleep(Duration::from_millis(20));
            assert!(take_now(&mut decoder).is_empty(), "nothing sent twice");

            // Freed picture is sent again at its next show.
            decoder.forget(first);
            decoder.request(first, PictureFile::Built(file));
            assert_eq!(take_all(&mut decoder, 1).len(), 1);
        }

        /// Lazy picture a frame names goes to the thread and is uploaded by
        /// a later frame; freed while no page names it, its next show
        /// decodes it again; a frame that asks for everything now decodes
        /// it at once.
        ///
        /// Ignored unless asked for: needs a GPU adapter.
        #[test]
        #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
        fn a_lazy_picture_is_uploaded_by_a_later_frame_and_again_after_it_was_freed() {
            let gpu: crate::gpu::Gpu = crate::gpu::Gpu::new().expect("this test needs a GPU adapter");
            let mut renderer: UiRenderer = UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
            let keys = gogo_ui::Images::from_names(["res://assets/late.png"]);
            let key: ImageKey = keys.get("res://assets/late.png").expect("the key");
            let mut images: ImageTable = ImageTable::new(keys, vec![Some(PictureFile::Built(png_bytes()))], vec![true], vec![Some(WholeSizePx::new(2, 2))]);
            images.set_release_unused(&[key]);
            let mut loader: PictureLoader = PictureLoader::default();
            let frame = |loader: &mut PictureLoader, images: &mut ImageTable, renderer: &mut UiRenderer, lazy: LazyPictures| -> usize { loader.upload_for_draws(images, renderer, &gpu.device, &gpu.queue, lazy, |wanted| wanted.push(key)) };
            let frames_until_uploaded = |loader: &mut PictureLoader, images: &mut ImageTable, renderer: &mut UiRenderer| {
                assert_eq!(frame(loader, images, renderer, LazyPictures::OnThread), 0, "the frame that first names it uploads nothing");
                assert!(loader.is_loading() && images.pending_bytes(key).is_some(), "on the thread, still to decode");
                let deadline: Instant = Instant::now() + Duration::from_secs(5);
                while frame(loader, images, renderer, LazyPictures::OnThread) == 0 {
                    assert!(Instant::now() < deadline, "the picture never landed");
                    std::thread::yield_now();
                }
                assert!(!loader.is_loading() && images.pending_bytes(key).is_none(), "uploaded");
            };
            frames_until_uploaded(&mut loader, &mut images, &mut renderer);
            assert_eq!(frame(&mut loader, &mut images, &mut renderer, LazyPictures::OnThread), 0, "uploaded once");

            assert_eq!(loader.release_unshown(&mut images, &mut renderer, &gpu.device, |live| live[key.index()] = true), 0, "a live page names it");
            assert_eq!(loader.release_unshown(&mut images, &mut renderer, &gpu.device, |_| {}), 1, "no live page names it");
            assert!(images.pending_bytes(key).is_some(), "to decode again");
            frames_until_uploaded(&mut loader, &mut images, &mut renderer);

            images.forget_uploads();
            assert_eq!(frame(&mut loader, &mut images, &mut renderer, LazyPictures::Now), 1, "decoded in the frame that asks for everything now");
        }

        /// Three lazy pictures, decoded and not uploaded: two a page
        /// made ahead names, one a page on screen names too.
        ///
        /// - A frame uploads the one its draw commands name and leaves
        ///   the two others: they cost that frame nothing.
        /// - A frame whose time for late pictures is over uploads one
        ///   picture it draws and keeps frames coming for the next.
        /// - A piece of warming whose time is over uploads one, oldest
        ///   first, and says more wait.
        ///
        /// Ignored unless asked for: needs a GPU adapter.
        #[test]
        #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
        fn a_frame_uploads_only_pictures_it_draws_and_a_warm_piece_one_at_least() {
            let gpu: crate::gpu::Gpu = crate::gpu::Gpu::new().expect("this test needs a GPU adapter");
            let mut renderer: UiRenderer = UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
            let names: [&str; 3] = ["res://assets/a.png", "res://assets/b.png", "res://assets/c.png"];
            let keys = gogo_ui::Images::from_names(names);
            let [a, b, c]: [ImageKey; 3] = names.map(|name| keys.get(name).expect("the key"));
            let mut images: ImageTable = ImageTable::new(keys, vec![Some(PictureFile::Built(png_bytes())); 3], vec![true; 3], vec![Some(WholeSizePx::new(2, 2)); 3]);
            let mut loader: PictureLoader = PictureLoader::default();
            let past: Instant = Instant::now();

            // A page made ahead names all three: all go to the thread.
            assert!(loader.request_ahead(&images, |wanted| wanted.extend([a, b, c])), "three to come");
            let deadline: Instant = Instant::now() + Duration::from_secs(5);
            while loader.decoded.len() < 3 {
                assert!(Instant::now() < deadline, "the pictures never landed");
                loader.take_decoded();
                std::thread::yield_now();
            }
            assert!(!loader.is_loading(), "all three decoded: no frame is needed for them");

            // A frame that draws b alone.
            assert_eq!(loader.upload_for_draws(&mut images, &mut renderer, &gpu.device, &gpu.queue, LazyPictures::OnThread, |wanted| wanted.push(b)), 1);
            assert!(images.pending_bytes(b).is_none(), "the frame uploaded the picture it draws");
            assert!(images.pending_bytes(a).is_some() && images.pending_bytes(c).is_some(), "and left the two it does not draw");
            assert!(!loader.is_loading() && loader.has_decoded(), "they wait for a piece of warming, and keep no frame coming");

            // A frame that draws a and c, its time for late pictures over.
            assert_eq!(loader.upload_for_draws_until(&mut images, &mut renderer, &gpu.device, &gpu.queue, LazyPictures::OnThread, Some(past), |wanted| wanted.extend([a, c])), 1, "one at least");
            assert!(images.pending_bytes(a).is_none() && images.pending_bytes(c).is_some(), "the older one first");
            assert!(loader.is_loading(), "frames keep coming for the one it left");

            // A piece of warming, its time over: the one that is left.
            assert_eq!(loader.upload_decoded(&mut images, &mut renderer, &gpu.device, &gpu.queue, past), 1);
            assert!(images.pending_bytes(c).is_none() && !loader.has_decoded());
            assert!(!loader.request_ahead(&images, |wanted| wanted.extend([a, b, c])), "none to come");
        }

        /// A load group a page asks for: its pictures go to the decode
        /// thread, and frames upload them, one at least when the time for
        /// late pictures is over, though no frame draws them. The page
        /// hears the group loaded after the last one. A renderer made new
        /// loads it again. Unloaded, the group's pictures no page shows
        /// leave the GPU.
        ///
        /// Ignored unless asked for: needs a GPU adapter.
        #[test]
        #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
        fn a_load_group_loads_a_few_pictures_a_frame_and_is_freed_together() {
            let gpu: crate::gpu::Gpu = crate::gpu::Gpu::new().expect("this test needs a GPU adapter");
            let mut renderer: UiRenderer = UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
            let names: [&str; 3] = ["res://assets/a.png", "res://assets/b.png", "res://assets/c.png"];
            let keys = gogo_ui::Images::from_names(names);
            let [a, b, c]: [ImageKey; 3] = names.map(|name| keys.get(name).expect("the key"));
            let mut images: ImageTable = ImageTable::new(keys, vec![Some(PictureFile::Built(png_bytes())); 3], vec![false; 3], vec![Some(WholeSizePx::new(2, 2)); 3]);
            let forest: crate::LoadGroup = crate::LoadGroup::from_index(0);
            const IN_FOREST: crate::PictureLoad = crate::PictureLoad { loading: gogo_ui::prop::Loading::Eager, load_group: Some(crate::LoadGroup::from_index(0)) };
            const LOADS: crate::PictureLoads = crate::PictureLoads { pictures: &[("res://assets/a.png", IN_FOREST), ("res://assets/b.png", IN_FOREST)], groups: &["forest"] };
            images.set_loads(&LOADS);
            let mut loader: PictureLoader = PictureLoader::default();
            let past: Instant = Instant::now();
            let page: crate::pages::PageId = crate::pages::PageId::from_index(2);

            images.load_group(forest, Some(page));
            loader.request_load_groups(&mut images);
            assert!(loader.is_loading(), "on the decode thread");
            let deadline: Instant = Instant::now() + Duration::from_secs(5);
            while loader.decoded.len() < 2 {
                assert!(Instant::now() < deadline, "the pictures never landed");
                loader.take_decoded();
                std::thread::yield_now();
            }
            // A frame that draws c alone, its time for late pictures over.
            assert_eq!(loader.upload_for_draws_until(&mut images, &mut renderer, &gpu.device, &gpu.queue, LazyPictures::OnThread, Some(past), |wanted| wanted.push(c)), 1, "c, decoded in the frame: the group waits");
            assert_eq!(loader.upload_for_draws_until(&mut images, &mut renderer, &gpu.device, &gpu.queue, LazyPictures::OnThread, Some(past), |_| {}), 1, "one at least, though no frame draws it");
            images.tell_loaded_groups();
            assert!(images.groups.take_to_tell().is_empty() && images.group_progress(forest).loaded == 1, "one of two");
            assert_eq!(loader.upload_for_draws_until(&mut images, &mut renderer, &gpu.device, &gpu.queue, LazyPictures::OnThread, Some(past), |_| {}), 1);
            images.tell_loaded_groups();
            assert_eq!(images.groups.take_to_tell(), [(page, forest)]);
            assert!(images.pending_bytes(a).is_none() && images.pending_bytes(b).is_none());

            // A renderer made new: the group loads again, its pictures
            // sent to the thread anew.
            images.forget_uploads();
            loader.forget_requests();
            assert!(images.groups.is_loading() && images.group_progress(forest).loaded == 0);
            loader.request_load_groups(&mut images);
            let deadline: Instant = Instant::now() + Duration::from_secs(5);
            while images.group_progress(forest).loaded < 2 {
                assert!(Instant::now() < deadline, "the group never loaded again");
                let _ = loader.upload_for_draws_until(&mut images, &mut renderer, &gpu.device, &gpu.queue, LazyPictures::OnThread, None, |wanted| wanted.push(c));
                std::thread::yield_now();
            }

            images.unload_group(forest);
            assert!(images.groups.take_release_due());
            assert_eq!(loader.release_unshown(&mut images, &mut renderer, &gpu.device, |live| live[a.index()] = true), 1, "b: a live page shows a");
            assert!(images.pending_bytes(b).is_some() && images.pending_bytes(c).is_none(), "c is in no group: it stays");
            assert!(images.can_release(b) && !images.is_lazy(b), "freed again with the last page that shows it; shown again, decoded in that frame, as its `loading` says");
        }

        /// A piece of warming whose time is over uploads one of two
        /// decoded pictures, and the next piece the other.
        ///
        /// Ignored unless asked for: needs a GPU adapter.
        #[test]
        #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
        fn a_warm_piece_whose_time_is_over_uploads_one_picture() {
            let gpu: crate::gpu::Gpu = crate::gpu::Gpu::new().expect("this test needs a GPU adapter");
            let mut renderer: UiRenderer = UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
            let names: [&str; 2] = ["res://assets/a.png", "res://assets/b.png"];
            let keys = gogo_ui::Images::from_names(names);
            let [a, b]: [ImageKey; 2] = names.map(|name| keys.get(name).expect("the key"));
            let mut images: ImageTable = ImageTable::new(keys, vec![Some(PictureFile::Built(png_bytes())); 2], vec![true; 2], vec![Some(WholeSizePx::new(2, 2)); 2]);
            let mut loader: PictureLoader = PictureLoader::default();
            let past: Instant = Instant::now();
            assert!(loader.request_ahead(&images, |wanted| wanted.extend([a, b])));
            let deadline: Instant = Instant::now() + Duration::from_secs(5);
            while loader.decoded.len() < 2 {
                assert!(Instant::now() < deadline, "the pictures never landed");
                loader.take_decoded();
                std::thread::yield_now();
            }
            assert_eq!(loader.upload_decoded(&mut images, &mut renderer, &gpu.device, &gpu.queue, past), 1);
            assert!(images.pending_bytes(a).is_none() && images.pending_bytes(b).is_some(), "the older one");
            assert!(loader.has_decoded() && loader.request_ahead(&images, |wanted| wanted.extend([a, b])), "one waits: the page is not warm yet");
            assert_eq!(loader.upload_decoded(&mut images, &mut renderer, &gpu.device, &gpu.queue, past), 1);
            assert!(!loader.has_decoded() && !loader.request_ahead(&images, |wanted| wanted.extend([a, b])));
        }

        /// File that does not decode still lands, with no pixels, so a
        /// loop is not kept awake for it for good.
        #[test]
        fn a_picture_that_does_not_decode_still_lands() {
            let mut decoder: LazyDecoder = LazyDecoder::default();
            decoder.request(ImageKey::from_index(0), PictureFile::Built(b"no picture"));
            let landed: VecDeque<Landed> = take_all(&mut decoder, 1);
            assert_eq!(landed.len(), 1);
            assert!(landed[0].pixels.is_none());
            assert!(!decoder.is_decoding());
        }
    }
}
