//! Pictures a text names by their addresses: Markdown's
//! `![words](address)` on a Label or a Document (docs/todo-richtext.md,
//! RT7).
//!
//! - A `res://` picture is the build's: its key and its size are known
//!   from the start, so it shows in the text's first frame.
//! - A file's picture, and with the cargo feature `web_pictures` a web
//!   picture, is read and decoded on a thread of its own. Its words show
//!   until it lands; then each text that waited for it is written again
//!   (`TextMeasure::pictures_serial`).
//! - Each file is capped: its bytes (`MAX_FILE_BYTES`) and its pixels
//!   (`MAX_PICTURE_PIXELS`, made smaller to fit).
//! - The pictures of texts share a GPU budget (`GPU_BUDGET_BYTES`): past
//!   it, the one drawn longest ago that this frame does not draw lets its
//!   pixels go, and is decoded again from its kept file when it shows.
//!
//! Needed because a Markdown file or an AI's reply names its pictures by
//! address: no build holds them.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use gogo_ui::FoundPicture;

use crate::pages::ImageTable;

/// What the program knows of the pictures its texts named, by address.
#[derive(Default)]
pub struct TextPictures {
    /// Each address a text named, with its folder, and what is known of
    /// it. Searched one by one: a text names tens of pictures.
    known: RefCell<Vec<Known>>,
    /// Counts the pictures that landed or failed
    /// (`TextMeasure::pictures_serial`).
    serial: Cell<u64>,
    /// How many pictures are out on the thread: a frame takes what
    /// landed only while some are.
    in_flight: Cell<usize>,
    #[cfg(feature = "gpu")]
    loads: RefCell<loads::Loads>,
}

/// An address a text named, and what is known of its picture.
struct Known {
    address: String,
    folder: Option<PathBuf>,
    found: FoundPicture,
}

impl TextPictures {
    /// The picture at `address` (`TextMeasure::find_picture`): the
    /// build's for `res://`, else one read from a file or the web,
    /// `Loading` until it lands. A relative path is read against `folder`;
    /// with none, and for an address that is neither, `Missing`.
    pub(crate) fn find(&self, address: &str, folder: Option<&Path>, images: &ImageTable) -> FoundPicture {
        if address.starts_with("res://") {
            return match images.get(address).and_then(|key| Some((key, images.size(key)?))) {
                Some((image, size)) => FoundPicture::Ready { image, size },
                None => FoundPicture::Missing,
            };
        }
        let mut known = self.known.borrow_mut();
        if let Some(kept) = known.iter().find(|kept| kept.address == address && kept.folder.as_deref() == folder) {
            return kept.found;
        }
        let index: usize = known.len();
        let found: FoundPicture = match source_of(address, folder) {
            Some(source) => self.load(index, source),
            None => FoundPicture::Missing,
        };
        known.push(Known { address: address.to_string(), folder: folder.map(Path::to_path_buf), found });
        found
    }

    /// `TextMeasure::pictures_serial`.
    pub(crate) fn serial(&self) -> u64 {
        self.serial.get()
    }

    /// Whether a picture is out on the thread.
    pub(crate) fn is_loading(&self) -> bool {
        self.in_flight.get() != 0
    }

    /// Sends `source` to the thread as picture `index` of `known`.
    #[cfg(feature = "gpu")]
    fn load(&self, index: usize, source: Source) -> FoundPicture {
        if self.loads.borrow_mut().ask(loads::Ask::Load { index, source }) {
            self.in_flight.set(self.in_flight.get() + 1);
            FoundPicture::Loading
        } else {
            FoundPicture::Missing
        }
    }

    /// With no GPU feature the program decodes no picture: a text shows
    /// the build's pictures alone.
    #[cfg(not(feature = "gpu"))]
    fn load(&self, _index: usize, _source: Source) -> FoundPicture {
        FoundPicture::Missing
    }
}

/// Where a picture that is not the build's is read from.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
enum Source {
    File(PathBuf),
    #[cfg(feature = "web_pictures")]
    Web(String),
}

/// Where `address` is read from: a web address with the feature
/// `web_pictures`, a `file://` address, an absolute path, or a relative
/// one against `folder`. `None` for anything else.
fn source_of(address: &str, folder: Option<&Path>) -> Option<Source> {
    if address.starts_with("http://") || address.starts_with("https://") {
        #[cfg(feature = "web_pictures")]
        return Some(Source::Web(address.to_string()));
        #[cfg(not(feature = "web_pictures"))]
        return None;
    }
    let path: &str = match address.strip_prefix("file://") {
        // `file:///C:/notes/a.png` on Windows, `file:///home/a.png`.
        Some(rest) if rest.len() > 2 && rest.as_bytes()[0] == b'/' && rest.as_bytes()[2] == b':' => &rest[1..],
        Some(rest) => rest,
        // Another scheme (`data:`, `ftp://`) is read by nothing here.
        None if address.contains("://") || address.starts_with("data:") => return None,
        None => address,
    };
    let path: &Path = Path::new(path);
    if path.is_absolute() {
        return Some(Source::File(path.to_path_buf()));
    }
    folder.map(|folder| Source::File(folder.join(path)))
}

#[cfg(feature = "gpu")]
pub(crate) use loads::decode;

#[cfg(feature = "gpu")]
mod loads {
    use std::sync::Arc;
    use std::sync::mpsc::{self, Receiver, Sender};

    use gogo_ui::{FoundPicture, ImageKey, WholeSizePx};

    use super::{Source, TextPictures};
    use crate::pages::ImageTable;

    /// The most bytes a picture's file may have, read or downloaded: past
    /// it, the picture is not loaded and its words show.
    const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

    /// The most pixels a picture keeps: a bigger one is made smaller to it,
    /// its shape kept. 8 Mpx is 32 MB on the GPU.
    const MAX_PICTURE_PIXELS: u64 = 8 * 1024 * 1024;

    /// The longest side a picture keeps: GPUs of 2014 take textures of 4096
    /// pixels a side at most.
    const MAX_PICTURE_SIDE: u32 = 4096;

    /// The most pixels a file may say it has before it is decoded: a bigger
    /// one is not decoded at all, so a small file that unpacks to gigabytes
    /// costs nothing.
    const MAX_DECODED_PIXELS: u64 = 100 * 1024 * 1024;

    /// How many bytes of the GPU the pictures of texts may hold together
    /// before the one drawn longest ago lets its pixels go.
    const GPU_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

    /// A picture's file, kept after its decode so a picture that let its
    /// pixels go decodes again with no read.
    type File = Arc<[u8]>;

    /// What the thread is asked.
    pub(super) enum Ask {
        /// Read and decode picture `index` of `TextPictures::known`.
        Load { index: usize, source: Source },
        /// Decode again the picture `key`, from its kept file.
        Decode { key: ImageKey, file: File },
    }

    /// What the thread hands back.
    enum Done {
        Loaded { index: usize, picture: Result<(Decoded, File), String> },
        Decoded { key: ImageKey, picture: Option<Decoded> },
    }

    /// Pixels: the size, then straight-alpha sRGB bytes, four a pixel.
    pub(crate) type Decoded = (WholeSizePx, Vec<u8>);

    /// A picture of a text that landed: what the GPU holds of it.
    struct Landed {
        key: ImageKey,
        file: File,
        /// Its pixels' bytes on the GPU.
        bytes: u64,
        /// Its pixels wait for the GPU: just landed, or decoded again.
        pixels: Option<Decoded>,
        is_on_gpu: bool,
        /// Sent to the thread to decode again.
        is_decoding: bool,
        /// The last GPU frame that drew it.
        drawn_at: u64,
    }

    /// The thread and the pictures that came back from it.
    #[derive(Default)]
    pub(super) struct Loads {
        worker: Option<(Sender<Ask>, Receiver<Done>)>,
        /// Wakes the program's loop when a picture lands; taken by the
        /// thread when it starts.
        wake: Option<Box<dyn Fn() + Send>>,
        landed: Vec<Landed>,
        /// Counts the GPU frames (`TextPictures::frame_gpu`).
        frame: u64,
        /// The thread took a wake when it started: it wakes the loop.
        has_woken: bool,
    }

    impl Loads {
        /// Sends `ask` to the thread, started on the first ask.
        ///
        /// Returns false when the thread is gone.
        pub(super) fn ask(&mut self, ask: Ask) -> bool {
            if self.worker.is_none() {
                self.has_woken = self.wake.is_some();
                self.worker = Some(spawn_worker(self.wake.take()));
            }
            self.worker.as_ref().is_some_and(|(sender, _)| sender.send(ask).is_ok())
        }
    }

    impl TextPictures {
        /// Wakes the loop each time a picture lands, from the thread.
        ///
        /// Needed by a loop that sleeps while nothing moves: the picture
        /// shows when it lands, not at the next touch.
        pub(crate) fn set_wake(&self, wake: Box<dyn Fn() + Send>) {
            self.loads.borrow_mut().wake = Some(wake);
        }

        /// Takes the pictures that landed since the last call: each one
        /// gets a key in `images` and its size there, and waits for the
        /// GPU (`frame_gpu`); one that failed is `Missing`. Never waits.
        ///
        /// Returns whether one landed or failed: each text that waited
        /// for one is written again (`Runtime::is_picture_loading`).
        pub(crate) fn take_landed(&self, images: &mut ImageTable) -> bool {
            let mut loads = self.loads.borrow_mut();
            let Some((_, receiver)) = &loads.worker else { return false };
            let done: Vec<Done> = receiver.try_iter().collect();
            if done.is_empty() {
                return false;
            }
            let mut known = self.known.borrow_mut();
            let mut has_news: bool = false;
            for done in done {
                match done {
                    Done::Loaded { index, picture } => {
                        self.in_flight.set(self.in_flight.get().saturating_sub(1));
                        has_news = true;
                        let Some(kept) = known.get_mut(index) else { continue };
                        match picture {
                            Ok(((size, rgba), file)) => {
                                let key: ImageKey = images.intern(&format!("turbodot://text-picture/{index}"));
                                images.set_size(key, size);
                                kept.found = FoundPicture::Ready { image: key, size };
                                let bytes: u64 = rgba.len() as u64;
                                let frame: u64 = loads.frame;
                                loads.landed.push(Landed { key, file, bytes, pixels: Some((size, rgba)), is_on_gpu: false, is_decoding: false, drawn_at: frame });
                            }
                            Err(why) => {
                                log::warn!("TURBODOT_TEXT_PICTURE {}: {why}", kept.address);
                                kept.found = FoundPicture::Missing;
                            }
                        }
                    }
                    Done::Decoded { key, picture } => {
                        self.in_flight.set(self.in_flight.get().saturating_sub(1));
                        if let Some(landed) = loads.landed.iter_mut().find(|landed| landed.key == key) {
                            landed.is_decoding = false;
                            landed.pixels = picture;
                        }
                    }
                }
            }
            if has_news {
                self.serial.set(self.serial.get() + 1);
            }
            has_news
        }

        /// A GPU frame's part: asks the thread to decode again each
        /// picture `drawn` names that let its pixels go, uploads the
        /// pixels that wait, and lets the pixels of the pictures drawn
        /// longest ago go while the pictures hold more than the budget
        /// (`GPU_BUDGET_BYTES`). `drawn`: the pictures of texts this frame
        /// draws (`PageStack::text_pictures_of`).
        pub(crate) fn frame_gpu(&self, images: &mut ImageTable, renderer: &mut gogo_wgpu::UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, drawn: &[ImageKey]) {
            let mut loads = self.loads.borrow_mut();
            if loads.landed.is_empty() {
                return;
            }
            loads.frame += 1;
            let frame: u64 = loads.frame;
            let mut asks: Vec<Ask> = Vec::new();
            for landed in loads.landed.iter_mut() {
                if !drawn.contains(&landed.key) {
                    continue;
                }
                landed.drawn_at = frame;
                if !landed.is_on_gpu && landed.pixels.is_none() && !landed.is_decoding {
                    landed.is_decoding = true;
                    asks.push(Ask::Decode { key: landed.key, file: landed.file.clone() });
                }
            }
            for ask in asks {
                if loads.ask(ask) {
                    self.in_flight.set(self.in_flight.get() + 1);
                }
            }
            let mut held: u64 = 0;
            for landed in loads.landed.iter_mut() {
                if let Some((size, rgba)) = landed.pixels.take() {
                    images.upload_image(renderer, device, queue, landed.key, &rgba, size);
                    landed.is_on_gpu = true;
                }
                if landed.is_on_gpu {
                    held += landed.bytes;
                }
            }
            while held > GPU_BUDGET_BYTES {
                let Some(oldest) = loads.landed.iter_mut().filter(|landed| landed.is_on_gpu && landed.drawn_at != frame).min_by_key(|landed| landed.drawn_at) else { break };
                renderer.release_image(device, oldest.key);
                oldest.is_on_gpu = false;
                held -= oldest.bytes;
            }
        }

        /// Whether a picture of a text landed: a GPU frame then looks for
        /// the ones it draws (`frame_gpu`).
        pub(crate) fn has_landed(&self) -> bool {
            !self.loads.borrow().landed.is_empty()
        }

        /// Whether a picture is out on the thread and nothing wakes the
        /// loop when it lands (`set_wake`): the loop keeps drawing until it
        /// does.
        pub(crate) fn is_loading_unwoken(&self) -> bool {
            let loads = self.loads.borrow();
            self.is_loading() && loads.wake.is_none() && !loads.has_woken
        }

        /// Marks every picture of a text as not on the GPU.
        ///
        /// Needed for a renderer that was made new: it has none of them.
        pub(crate) fn forget_uploads(&self) {
            for landed in self.loads.borrow_mut().landed.iter_mut() {
                landed.is_on_gpu = false;
            }
        }
    }

    /// Starts the thread that reads and decodes pictures of texts, one
    /// at a time, in the order asked. `wake` wakes the program's loop
    /// after each.
    fn spawn_worker(wake: Option<Box<dyn Fn() + Send>>) -> (Sender<Ask>, Receiver<Done>) {
        let (ask_sender, ask_receiver) = mpsc::channel::<Ask>();
        let (done_sender, done_receiver) = mpsc::channel::<Done>();
        let started = std::thread::Builder::new().name("turbodot-text-pictures".to_string()).spawn(move || {
            #[cfg(feature = "web_pictures")]
            let mut agent: Option<ureq::Agent> = None;
            for ask in ask_receiver {
                let done: Done = match ask {
                    Ask::Load { index, source } => {
                        let file: Result<Vec<u8>, String> = match source {
                            Source::File(path) => read_file(&path),
                            #[cfg(feature = "web_pictures")]
                            Source::Web(url) => download(agent.get_or_insert_with(web_agent), &url),
                        };
                        let picture: Result<(Decoded, File), String> = file.and_then(|file| {
                            let decoded: Decoded = decode(&file)?;
                            Ok((decoded, File::from(file)))
                        });
                        Done::Loaded { index, picture }
                    }
                    Ask::Decode { key, file } => Done::Decoded { key, picture: decode(&file).ok() },
                };
                if done_sender.send(done).is_err() {
                    return; // the program is gone
                }
                if let Some(wake) = &wake {
                    wake();
                }
            }
        });
        if let Err(e) = started {
            log::warn!("TURBODOT_TEXT_PICTURE the thread did not start: {e}");
        }
        (ask_sender, done_receiver)
    }

    /// The bytes of the file at `path`, refused past `MAX_FILE_BYTES`.
    fn read_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
        let length: u64 = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
        if length > MAX_FILE_BYTES {
            return Err(format!("{length} bytes, more than the {MAX_FILE_BYTES} a picture of a text may have"));
        }
        std::fs::read(path).map_err(|e| e.to_string())
    }

    /// Decodes `file` to pixels, made smaller to `MAX_PICTURE_PIXELS` and
    /// `MAX_PICTURE_SIDE` with its shape kept. A file that says it has
    /// more than `MAX_DECODED_PIXELS` is not decoded.
    pub(crate) fn decode(file: &[u8]) -> Result<Decoded, String> {
        let reader = image::ImageReader::new(std::io::Cursor::new(file)).with_guessed_format().map_err(|e| e.to_string())?;
        let (width, height): (u32, u32) = reader.into_dimensions().map_err(|e| e.to_string())?;
        if u64::from(width) * u64::from(height) > MAX_DECODED_PIXELS {
            return Err(format!("{width}x{height}, more than the {MAX_DECODED_PIXELS} pixels a picture may have"));
        }
        let mut picture: image::DynamicImage = image::load_from_memory(file).map_err(|e| e.to_string())?;
        let pixels: u64 = u64::from(width) * u64::from(height);
        let scale: f64 = (MAX_PICTURE_PIXELS as f64 / pixels as f64).sqrt().min(f64::from(MAX_PICTURE_SIDE) / f64::from(width.max(height))).min(1.0);
        if scale < 1.0 {
            let (w, h): (u32, u32) = (((f64::from(width) * scale) as u32).max(1), ((f64::from(height) * scale) as u32).max(1));
            picture = picture.resize_exact(w, h, image::imageops::FilterType::Triangle);
        }
        let rgba: image::RgbaImage = picture.to_rgba8();
        Ok((WholeSizePx::new(rgba.width(), rgba.height()), rgba.into_raw()))
    }

    /// The web client the thread downloads with: `ureq` on `rustls` with
    /// `aws-lc-rs` for its cryptography, its own certificates
    /// (`webpki-roots`), 30 seconds for a picture at most.
    ///
    /// `aws-lc-rs` because it offers a post-quantum key exchange first
    /// (X25519MLKEM768): a download someone records today stays
    /// unreadable to a computer that breaks the older exchanges
    /// (docs/todo-richtext.md, RT7 step 3, the user's pick 2026-12-13).
    ///
    /// Gotcha: a program that sets `rustls`'s process-wide provider
    /// (`CryptoProvider::install_default`) gets that one here instead.
    #[cfg(feature = "web_pictures")]
    fn web_agent() -> ureq::Agent {
        ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(30))).build().new_agent()
    }

    /// The bytes at `url`, refused past `MAX_FILE_BYTES`.
    #[cfg(feature = "web_pictures")]
    fn download(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
        let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
        response.body_mut().with_config().limit(MAX_FILE_BYTES).read_to_vec().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gogo_ui::ImageKey;

    /// A path is read where it says, a relative one against the text's
    /// folder; a web address only with the feature; another scheme never.
    #[test]
    fn an_address_is_read_from_its_file_or_the_web() {
        let folder: &Path = Path::new("notes");
        let file = |address: &str, folder: Option<&Path>| match source_of(address, folder) {
            Some(Source::File(path)) => Some(path),
            _ => None,
        };
        assert_eq!(file("maps/north.png", Some(folder)), Some(PathBuf::from("notes").join("maps/north.png")));
        assert!(source_of("maps/north.png", None).is_none(), "a relative path with no folder");
        assert!(source_of("data:image/png;base64,AAAA", Some(folder)).is_none());
        assert!(source_of("ftp://example.com/a.png", Some(folder)).is_none());
        let absolute: PathBuf = std::env::temp_dir().join("a.png");
        assert_eq!(file(absolute.to_str().expect("a path in letters"), None), Some(absolute.clone()));
        assert_eq!(file(&format!("file://{}", absolute.to_str().expect("a path in letters")), None).map(|path| path.is_absolute()), Some(true));
        let web: bool = matches!(source_of("https://example.com/a.png", None), Some(Source::File(_)));
        assert!(!web, "a web address is never a file");
        #[cfg(feature = "web_pictures")]
        assert!(matches!(source_of("https://example.com/a.png", None), Some(Source::Web(_))));
        #[cfg(not(feature = "web_pictures"))]
        assert!(source_of("https://example.com/a.png", None).is_none());
    }

    /// A png of `width` by `height` pixels, all clear.
    #[cfg(feature = "gpu")]
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes: Vec<u8> = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("a png header");
            writer.write_image_data(&vec![0; (width * height * 4) as usize]).expect("the pixels");
        }
        bytes
    }

    /// A file's picture is `Loading` until it lands from the thread, then
    /// its key and its size, which the table knows for layout; a file that
    /// is not there lands as `Missing`. Each address is read once.
    ///
    /// Red when a picture never lands, lands with no size, or a missing
    /// file keeps its text waiting.
    #[cfg(feature = "gpu")]
    #[test]
    fn a_files_picture_loads_on_the_thread() {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_text_pictures_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        std::fs::write(folder.join("dot.png"), png(3, 2)).expect("the picture's file");
        let mut images: ImageTable = ImageTable::from_keys(gogo_ui::Images::default());
        let pictures: TextPictures = TextPictures::default();
        assert_eq!(pictures.find("dot.png", Some(&folder), &images), FoundPicture::Loading);
        assert_eq!(pictures.find("none.png", Some(&folder), &images), FoundPicture::Loading);
        assert_eq!(pictures.find("dot.png", Some(&folder), &images), FoundPicture::Loading, "asked once");
        assert_eq!(pictures.in_flight.get(), 2);
        let serial: u64 = pictures.serial();
        let deadline: std::time::Instant = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while pictures.is_loading() {
            assert!(std::time::Instant::now() < deadline, "the pictures never landed");
            pictures.take_landed(&mut images);
            std::thread::yield_now();
        }
        assert!(pictures.serial() > serial, "a text that waited asks again");
        match pictures.find("dot.png", Some(&folder), &images) {
            FoundPicture::Ready { image, size } => {
                assert_eq!(size, gogo_ui::WholeSizePx::new(3, 2));
                assert_eq!(images.size(image), Some(size), "layout knows its size");
            }
            other => panic!("the picture landed: {other:?}"),
        }
        assert_eq!(pictures.find("none.png", Some(&folder), &images), FoundPicture::Missing);
        assert!(pictures.has_landed());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A picture past the caps is made smaller to them, its shape kept.
    ///
    /// Red when a picture wider than a GPU of 2014 takes is kept whole, or
    /// a file that says it is 20000 by 20000 is read.
    #[cfg(feature = "gpu")]
    #[test]
    fn a_big_picture_is_made_smaller_to_the_caps() {
        let (size, rgba) = loads::decode(&png(5000, 10)).expect("the png decodes");
        assert_eq!(size, gogo_ui::WholeSizePx::new(4096, 8));
        assert_eq!(rgba.len(), 4096 * 8 * 4);
        assert!(loads::decode(b"no picture").is_err());
        // A png whose header says 20000 by 20000: refused before its
        // pixels are read.
        let mut huge: Vec<u8> = png(1, 1);
        huge[16..20].copy_from_slice(&20_000u32.to_be_bytes());
        huge[20..24].copy_from_slice(&20_000u32.to_be_bytes());
        let crc: u32 = crc32(&huge[12..29]);
        huge[29..33].copy_from_slice(&crc.to_be_bytes());
        assert!(loads::decode(&huge).is_err_and(|why| why.contains("pixels a picture may have")));
    }

    /// The CRC-32 a png chunk ends with, of its type and its data.
    ///
    /// Needed to write a png header by hand: a reader refuses a chunk
    /// whose CRC is wrong before it reads its size.
    #[cfg(feature = "gpu")]
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc: u32 = !0;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }

    /// The build's picture is known at once, by its key and its size; one
    /// the build does not hold is missing.
    #[test]
    fn a_build_picture_is_ready_at_once() {
        let keys = gogo_ui::Images::from_names(["res://assets/map.png"]);
        let key: ImageKey = keys.get("res://assets/map.png").expect("the key");
        let images: ImageTable = ImageTable::new(keys, vec![None], vec![false], vec![Some(gogo_ui::WholeSizePx::new(640, 480))]);
        let pictures: TextPictures = TextPictures::default();
        assert_eq!(pictures.find("res://assets/map.png", None, &images), FoundPicture::Ready { image: key, size: gogo_ui::WholeSizePx::new(640, 480) });
        assert_eq!(pictures.find("res://assets/none.png", None, &images), FoundPicture::Missing);
        assert_eq!(pictures.find("maps/north.png", None, &images), FoundPicture::Missing, "a relative path with no folder");
        assert!(!pictures.is_loading());
    }
}
