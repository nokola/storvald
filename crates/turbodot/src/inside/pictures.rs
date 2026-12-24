//! A set of pictures both programs use, whichever way it is shared: as the
//! outer program has it (`OuterPictures`) and as the guest does
//! (`GuestPictures`).

use std::sync::Mutex;

use gogo_ui::WholeSizePx;

use super::memory::{MemoryDrawing, MemoryPicture, SharedMemory};
use super::message::{ByteOrder, Drawn, GuestSize, NewPictures, PictureId, Rows};
#[cfg(windows)]
use super::textures_d3d12::{self, SharedTextures};

/// The sides of a set are whole numbers of these.
///
/// Needed so a guest whose box is dragged larger gets a new set every 256
/// pixels, not at each step: a set takes the graphics card 1 ms to make.
const SIDE_STEP_PX: u32 = 256;

/// How large the pictures of a new set are, for a guest of `size`: room to
/// grow, within what the graphics card can make.
fn size_with_room(size: WholeSizePx, largest_side: u32) -> WholeSizePx {
    let side = |side: u32| side.next_multiple_of(SIDE_STEP_PX).min(largest_side).max(side);
    WholeSizePx::new(side(size.w), side(size.h))
}

/// Which way a set is shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// With no copy, where both programs can open the same texture.
    Textures,
    /// Through memory: works everywhere.
    Memory,
}

/// A set as the outer program has it: textures, a picture in memory, or both.
pub(crate) struct OuterPictures {
    pub(crate) set: u32,
    size: WholeSizePx,
    #[cfg(windows)]
    textures: Option<SharedTextures>,
    memory: Mutex<Option<MemoryPicture>>,
}

impl OuterPictures {
    /// Makes set number `set` for a guest of `size`, shared by `way` if this
    /// PC can, else through memory. `word`: the guest's own, part of every name.
    /// `cpu_draws`: the guest's GPU has drawn nothing yet, so it needs memory in
    /// any case.
    ///
    /// Returns it with what to tell the guest, or why there is none.
    pub(crate) fn make(gpu: (&wgpu::Device, &wgpu::Queue), word: &str, set: u32, size: WholeSizePx, way: Way, cpu_draws: bool) -> Result<(OuterPictures, NewPictures), String> {
        let (device, queue): (&wgpu::Device, &wgpu::Queue) = gpu;
        let size: WholeSizePx = size_with_room(size, device.limits().max_texture_dimension_2d);
        let mut new: NewPictures = NewPictures { set, width_px: size.w, height_px: size.h, textures_d3d12: None, memory: None };
        #[cfg(windows)]
        let textures: Option<SharedTextures> = if way == Way::Textures { shared_textures(device, word, &mut new) } else { None };
        let _ = way;
        let memory: Option<MemoryPicture> = if cpu_draws || new.textures_d3d12.is_none() {
            let memory: MemoryPicture = MemoryPicture::make(device, queue, &format!("turbodot-{word}-{set}.picture"), size).map_err(|why| format!("no memory for the pictures: {why}"))?;
            new.memory = Some(memory.file().to_path_buf());
            Some(memory)
        } else {
            None
        };
        let pictures: OuterPictures = OuterPictures {
            set,
            size,
            #[cfg(windows)]
            textures,
            memory: Mutex::new(memory),
        };
        Ok((pictures, new))
    }

    /// Whether the set still serves a guest of `size`: it fits, and does not
    /// leave most of the set empty.
    pub(crate) fn serves(&self, size: WholeSizePx) -> bool {
        let area = |size: WholeSizePx| size.w as u64 * size.h as u64;
        size.w <= self.size.w && size.h <= self.size.h && area(self.size) <= 4 * area(size).max(SIDE_STEP_PX as u64 * SIDE_STEP_PX as u64)
    }

    /// On a thread that may wait: until `drawn` is there to show. One in memory
    /// is copied, so the guest may draw into the memory again.
    ///
    /// Returns false for one that never came: the guest is gone or its GPU
    /// hangs.
    pub(crate) fn wait_until_drawn(&self, drawn: &Drawn) -> bool {
        match drawn.picture {
            #[cfg(windows)]
            PictureId::Texture(number) => self.textures.as_ref().is_some_and(|textures| number < textures.textures.len() && textures.wait_until_drawn(drawn.fence)),
            #[cfg(not(windows))]
            PictureId::Texture(_) => false,
            PictureId::Memory => self.memory.lock().unwrap().as_ref().map(|memory| memory.upload(drawn)).is_some(),
        }
    }

    /// The outer program shows a texture no more.
    ///
    /// Returns the fence's value at which the guest may draw into it.
    pub(crate) fn let_go(&self, queue: &wgpu::Queue) -> u64 {
        #[cfg(windows)]
        if let Some(textures) = &self.textures {
            return textures.let_go(queue);
        }
        let _ = queue;
        0
    }

    /// The guest's GPU draws into the textures from now on.
    pub(crate) fn let_memory_go(&self) {
        *self.memory.lock().unwrap() = None;
    }

    pub(crate) fn texture(&self, picture: PictureId) -> Option<wgpu::Texture> {
        match picture {
            #[cfg(windows)]
            PictureId::Texture(number) => self.textures.as_ref()?.textures.get(number).cloned(),
            #[cfg(not(windows))]
            PictureId::Texture(_) => None,
            PictureId::Memory => self.memory.lock().unwrap().as_ref()?.texture(),
        }
    }

    /// Test instrument: the pixels of `drawn` as they lie in memory, which needs
    /// no GPU.
    pub(crate) fn debug_read_memory(&self, drawn: &Drawn) -> Option<Vec<u8>> {
        self.memory.lock().unwrap().as_ref().map(|memory| memory.debug_read(drawn))
    }
}

/// Makes the textures of `new` and writes their name into it. `None`: this PC
/// can share none.
#[cfg(windows)]
fn shared_textures(device: &wgpu::Device, word: &str, new: &mut NewPictures) -> Option<SharedTextures> {
    let name: String = format!("Local\\turbodot-{word}-{}", new.set);
    match SharedTextures::make(device, &name, WholeSizePx::new(new.width_px, new.height_px))? {
        Ok(textures) => {
            new.textures_d3d12 = Some(name);
            Some(textures)
        }
        Err(why) => {
            log::warn!("TURBODOT_INSIDE no shared textures, the pictures go through memory: {why}");
            None
        }
    }
}

/// A set as the guest's GPU has it.
pub(crate) struct GuestPictures {
    set: u32,
    size: WholeSizePx,
    drawing: Drawing,
    order: ByteOrder,
}

enum Drawing {
    #[cfg(windows)]
    Textures(SharedTextures),
    Memory(MemoryDrawing),
}

impl GuestPictures {
    /// Opens the set `new`, to be drawn into in `format`.
    ///
    /// Returns why this program cannot.
    pub(crate) fn open(device: &wgpu::Device, new: &NewPictures, format: wgpu::TextureFormat) -> Result<GuestPictures, String> {
        let size: WholeSizePx = WholeSizePx::new(new.width_px, new.height_px);
        let order: ByteOrder = match format {
            wgpu::TextureFormat::Rgba8Unorm => ByteOrder::Rgba,
            wgpu::TextureFormat::Bgra8Unorm => ByteOrder::Bgra,
            other => return Err(format!("its pictures are {other:?}")),
        };
        let drawing: Drawing = match (&new.textures_d3d12, &new.memory) {
            #[cfg(windows)]
            (Some(name), _) if format == textures_d3d12::FORMAT => Drawing::Textures(SharedTextures::open(device, name, size)?),
            (Some(_), _) => return Err("it draws in another format or on another system".to_string()),
            (None, Some(file)) => Drawing::Memory(MemoryDrawing::open(device, file, size, format).map_err(|why| format!("{}: {why}", file.display()))?),
            (None, None) => return Err("there are none".to_string()),
        };
        Ok(GuestPictures { set: new.set, size, drawing, order })
    }

    pub(crate) fn has_room_for(&self, size: WholeSizePx) -> bool {
        size.w <= self.size.w && size.h <= self.size.h
    }

    /// `None`: the GPU draws into no such picture.
    pub(crate) fn texture(&self, picture: PictureId) -> Option<&wgpu::Texture> {
        match (&self.drawing, picture) {
            #[cfg(windows)]
            (Drawing::Textures(textures), PictureId::Texture(number)) => textures.textures.get(number),
            (Drawing::Memory(memory), PictureId::Memory) => Some(memory.texture()),
            _ => None,
        }
    }

    /// Submits `encoder`, whose pass draws `picture`, and makes it one the
    /// outer program can show. `read_until`: the fence's value at which the
    /// outer program let it go.
    ///
    /// Returns what to tell the outer program, with `heard` not set.
    pub(crate) fn submit(&self, gpu: (&wgpu::Device, &wgpu::Queue), mut encoder: wgpu::CommandEncoder, picture: PictureId, read_until: u64, size: GuestSize) -> Drawn {
        let (device, queue): (&wgpu::Device, &wgpu::Queue) = gpu;
        let (fence, rows): (u64, Rows) = match &self.drawing {
            #[cfg(windows)]
            Drawing::Textures(textures) => {
                let fence: u64 = textures.draw_with_next_submit(queue, read_until);
                queue.submit([encoder.finish()]);
                (fence, Rows::default())
            }
            Drawing::Memory(memory) => {
                let _ = read_until;
                memory.copy_out(&mut encoder, size.size_px());
                queue.submit([encoder.finish()]);
                (0, memory.hand_over(device, size))
            }
        };
        Drawn { set: self.set, picture, size, fence, rows, order: self.order, heard: 0 }
    }
}

/// The picture in memory of a set as the guest's CPU draws it, until its GPU has
/// started.
pub(crate) struct CpuDrawing {
    set: u32,
    size: WholeSizePx,
    memory: SharedMemory,
}

impl CpuDrawing {
    /// `None`: the set has no memory, or this program cannot open it.
    pub(crate) fn open(new: &NewPictures) -> Option<CpuDrawing> {
        let size: WholeSizePx = WholeSizePx::new(new.width_px, new.height_px);
        match SharedMemory::open(new.memory.as_ref()?, size) {
            Ok(memory) => Some(CpuDrawing { set: new.set, size, memory }),
            Err(why) => {
                log::warn!("TURBODOT_INSIDE no picture before the GPU's: {why}");
                None
            }
        }
    }

    pub(crate) fn has_room_for(&self, size: WholeSizePx) -> bool {
        size.w <= self.size.w && size.h <= self.size.h
    }

    /// Hands over `bgrx`, a picture of `size` with its rows one after the other.
    ///
    /// Returns what to tell the outer program, with `heard` not set.
    pub(crate) fn hand_over(&self, bgrx: &[u8], size: GuestSize) -> Drawn {
        let rows: Rows = self.memory.write_picture(bgrx, size.size_px());
        Drawn { set: self.set, picture: PictureId::Memory, size, fence: 0, rows, order: ByteOrder::Bgra, heard: 0 }
    }
}

/// Every picture of the set `new`, for the guest to draw into: the outer program
/// shows none of them yet.
pub(crate) fn pictures_of(new: &NewPictures) -> impl Iterator<Item = PictureId> {
    #[cfg(windows)]
    let count: usize = if new.textures_d3d12.is_some() { textures_d3d12::COUNT } else { 0 };
    #[cfg(not(windows))]
    let count: usize = 0;
    (0..count).map(PictureId::Texture).chain(new.memory.is_some().then_some(PictureId::Memory))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_set_has_room_to_grow_within_the_graphics_card_s_limit() {
        assert_eq!(size_with_room(WholeSizePx::new(1280, 800), 16384), WholeSizePx::new(1280, 1024));
        assert_eq!(size_with_room(WholeSizePx::new(1281, 1), 16384), WholeSizePx::new(1536, 256));
        assert_eq!(size_with_room(WholeSizePx::new(2000, 100), 2048), WholeSizePx::new(2048, 256));
        assert_eq!(size_with_room(WholeSizePx::new(2047, 100), 2047), WholeSizePx::new(2047, 256));
    }
}
