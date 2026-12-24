//! A set of pictures both programs use, whichever way it is shared: as the
//! outer program has it (`OuterPictures`) and as the guest does
//! (`GuestPictures`).

use gogo_ui::WholeSizePx;

use super::memory::{MemoryDrawing, MemoryPicture};
use super::message::{ByteOrder, Drawn, GuestSize, KeptIn, NewPictures, Rows};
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

/// A set as the outer program has it.
pub(crate) struct OuterPictures {
    pub(crate) set: u32,
    pub(crate) size: WholeSizePx,
    kept: Kept,
}

enum Kept {
    #[cfg(windows)]
    Textures(SharedTextures),
    Memory(MemoryPicture),
}

impl OuterPictures {
    /// Makes set number `set` for a guest of `size`, shared by `way` if this
    /// PC can, else through memory. `word`: the guest's own, part of every name.
    ///
    /// Returns it with what to tell the guest, or why there is none.
    pub(crate) fn make(gpu: (&wgpu::Device, &wgpu::Queue), word: &str, set: u32, size: WholeSizePx, way: Way) -> Result<(OuterPictures, NewPictures), String> {
        let (device, queue): (&wgpu::Device, &wgpu::Queue) = gpu;
        let size: WholeSizePx = size_with_room(size, device.limits().max_texture_dimension_2d);
        let of = |kept: Kept, kept_in: KeptIn| (OuterPictures { set, size, kept }, NewPictures { set, width_px: size.w, height_px: size.h, kept_in });
        #[cfg(windows)]
        if way == Way::Textures {
            let name: String = format!("Local\\turbodot-{word}-{set}");
            match SharedTextures::make(device, &name, size) {
                Some(Ok(textures)) => return Ok(of(Kept::Textures(textures), KeptIn::TexturesD3d12 { name })),
                Some(Err(why)) => log::warn!("TURBODOT_INSIDE no shared textures, the pictures go through memory: {why}"),
                None => {}
            }
        }
        let _ = way;
        let memory: MemoryPicture = MemoryPicture::make(device, queue, &format!("turbodot-{word}-{set}.picture"), size).map_err(|why| format!("no memory for the pictures: {why}"))?;
        let file: std::path::PathBuf = memory.file().to_path_buf();
        Ok(of(Kept::Memory(memory), KeptIn::Memory { file }))
    }

    /// Whether the set still serves a guest of `size`: it fits, and does not
    /// leave most of the set empty.
    pub(crate) fn serves(&self, size: WholeSizePx) -> bool {
        let area = |size: WholeSizePx| size.w as u64 * size.h as u64;
        size.w <= self.size.w && size.h <= self.size.h && area(self.size) <= 4 * area(size).max(SIDE_STEP_PX as u64 * SIDE_STEP_PX as u64)
    }

    /// On a thread that may wait: until `drawn` is there to show.
    ///
    /// Returns false for one that never came: the guest is gone or its GPU
    /// hangs.
    pub(crate) fn wait_until_drawn(&self, drawn: &Drawn) -> bool {
        match &self.kept {
            #[cfg(windows)]
            Kept::Textures(textures) => drawn.picture < textures.textures.len() && textures.wait_until_drawn(drawn.fence),
            Kept::Memory(memory) => {
                memory.upload(drawn);
                true
            }
        }
    }

    /// Whether the guest may draw into a picture again as soon as
    /// `wait_until_drawn` returned: the outer program shows a copy.
    pub(crate) fn shows_a_copy(&self) -> bool {
        matches!(self.kept, Kept::Memory(_))
    }

    /// The outer program shows a picture no more.
    ///
    /// Returns the fence's value at which the guest may draw into it.
    pub(crate) fn let_go(&self, queue: &wgpu::Queue) -> u64 {
        match &self.kept {
            #[cfg(windows)]
            Kept::Textures(textures) => textures.let_go(queue),
            Kept::Memory(_) => {
                let _ = queue;
                0
            }
        }
    }

    pub(crate) fn texture(&self, picture: usize) -> Option<wgpu::Texture> {
        match &self.kept {
            #[cfg(windows)]
            Kept::Textures(textures) => textures.textures.get(picture).cloned(),
            Kept::Memory(memory) => {
                let _ = picture;
                memory.texture()
            }
        }
    }
}

/// A set as the guest has it.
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
        let drawing: Drawing = match &new.kept_in {
            #[cfg(windows)]
            KeptIn::TexturesD3d12 { name } if format == textures_d3d12::FORMAT => Drawing::Textures(SharedTextures::open(device, name, size)?),
            KeptIn::TexturesD3d12 { .. } => return Err("it draws in another format or on another system".to_string()),
            KeptIn::Memory { file } => Drawing::Memory(MemoryDrawing::open(device, file, size, format).map_err(|why| format!("{}: {why}", file.display()))?),
        };
        Ok(GuestPictures { set: new.set, size, drawing, order })
    }

    /// How many the guest draws into in turn.
    pub(crate) fn count(&self) -> usize {
        match &self.drawing {
            #[cfg(windows)]
            Drawing::Textures(textures) => textures.textures.len(),
            Drawing::Memory(_) => 1,
        }
    }

    pub(crate) fn has_room_for(&self, size: WholeSizePx) -> bool {
        size.w <= self.size.w && size.h <= self.size.h
    }

    pub(crate) fn texture(&self, picture: usize) -> &wgpu::Texture {
        match &self.drawing {
            #[cfg(windows)]
            Drawing::Textures(textures) => &textures.textures[picture],
            Drawing::Memory(memory) => {
                let _ = picture;
                memory.texture()
            }
        }
    }

    /// Submits `encoder`, whose pass draws `picture`, and makes it one the
    /// outer program can show. `read_until`: the fence's value at which the
    /// outer program let it go.
    ///
    /// Returns what to tell the outer program, with `heard` not set.
    pub(crate) fn submit(&self, gpu: (&wgpu::Device, &wgpu::Queue), mut encoder: wgpu::CommandEncoder, picture: usize, read_until: u64, size: GuestSize) -> Drawn {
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
