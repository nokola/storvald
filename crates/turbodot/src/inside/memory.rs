//! A picture in memory both programs see: the guest reads what its GPU drew
//! back and writes the rows that changed, the outer program sends those rows
//! to its own GPU.
//!
//! Needed wherever the two programs can open no texture together: another
//! graphics card, another graphics API than Direct3D 12, another OS. And for
//! what the guest's CPU draws until its GPU has started.
//!
//! The memory is a file both have mapped, so it is made and opened the same
//! way on every OS. Only one of them uses it at a time: the guest until it says
//! `Drawn`, the outer program until it says `Free`.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gogo_ui::WholeSizePx;
use memmap2::{MmapOptions, MmapRaw};

use super::message::{ByteOrder, Drawn, GuestSize, Rows};

const BYTES_PER_PIXEL: usize = 4;

/// The picture's bytes: rows of the set's width, one after the other.
pub(crate) struct SharedMemory {
    bytes: MmapRaw,
    size: WholeSizePx,
}

impl SharedMemory {
    fn len(size: WholeSizePx) -> usize {
        size.w as usize * size.h as usize * BYTES_PER_PIXEL
    }

    fn of_file(file: &File, size: WholeSizePx) -> io::Result<SharedMemory> {
        Ok(SharedMemory { bytes: MmapOptions::new().len(SharedMemory::len(size)).map_raw(file)?, size })
    }

    /// The guest opens the outer program's `file`, for pictures of `size`.
    pub(crate) fn open(file: &Path, size: WholeSizePx) -> io::Result<SharedMemory> {
        let opened: File = File::options().read(true).write(true).open(file)?;
        if opened.metadata()?.len() < SharedMemory::len(size) as u64 {
            return Err(io::Error::other("the picture's file is too short"));
        }
        SharedMemory::of_file(&opened, size)
    }

    /// The guest writes the rows of `drawn` that changed, which are one after
    /// the other: a picture of its CPU, of `size`.
    ///
    /// Returns those rows: from the first that changed to the last.
    pub(crate) fn write_picture(&self, drawn: &[u8], size: WholeSizePx) -> Rows {
        // SAFETY: the outer program said `Free`, or has not had it yet.
        let shared: &mut [u8] = unsafe { self.write() };
        write_changed_rows(drawn, size.w as usize * BYTES_PER_PIXEL, shared, self.row_bytes(), size)
    }

    fn row_bytes(&self) -> usize {
        self.size.w as usize * BYTES_PER_PIXEL
    }

    /// The bytes, to read.
    ///
    /// SAFETY: call it while it is this program's turn.
    unsafe fn read(&self) -> &[u8] {
        // SAFETY: mapped for as long as `self`, of this length.
        unsafe { std::slice::from_raw_parts(self.bytes.as_ptr(), self.bytes.len()) }
    }

    /// The bytes, to write.
    ///
    /// SAFETY: as `read`, and with no other use of them in this program.
    #[allow(clippy::mut_from_ref)]
    unsafe fn write(&self) -> &mut [u8] {
        // SAFETY: as in `read`; mapped to be written.
        unsafe { std::slice::from_raw_parts_mut(self.bytes.as_mut_ptr(), self.bytes.len()) }
    }
}

/// The outer program's side: the memory, and the texture its rows go to.
pub(crate) struct MemoryPicture {
    memory: SharedMemory,
    file: PathBuf,
    /// Open for as long as the guest may open it: Windows deletes the file
    /// when the last one closes it.
    _opened: File,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Made at the first picture, which says how its bytes follow each other.
    texture: Mutex<Option<wgpu::Texture>>,
}

impl MemoryPicture {
    /// Makes the file `name` and its memory for a picture of `size`.
    pub(crate) fn make(device: &wgpu::Device, queue: &wgpu::Queue, name: &str, size: WholeSizePx) -> io::Result<MemoryPicture> {
        let file: PathBuf = folder_in_memory().join(name);
        let opened: File = new_file(&file)?;
        opened.set_len(SharedMemory::len(size) as u64)?;
        Ok(MemoryPicture { memory: SharedMemory::of_file(&opened, size)?, file, _opened: opened, device: device.clone(), queue: queue.clone(), texture: Mutex::new(None) })
    }

    pub(crate) fn file(&self) -> &Path {
        &self.file
    }

    pub(crate) fn texture(&self) -> Option<wgpu::Texture> {
        self.texture.lock().unwrap().clone()
    }

    /// Sends the rows the guest wrote to the GPU. The guest may write again
    /// when this returns.
    pub(crate) fn upload(&self, drawn: &Drawn) {
        let format: wgpu::TextureFormat = match drawn.order {
            ByteOrder::Rgba => wgpu::TextureFormat::Rgba8Unorm,
            ByteOrder::Bgra => wgpu::TextureFormat::Bgra8Unorm,
        };
        let mut texture = self.texture.lock().unwrap();
        let is_first: bool = texture.as_ref().is_none_or(|texture| texture.format() != format);
        if is_first {
            *texture = Some(new_texture(&self.device, "a guest's picture", self.memory.size, format, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC));
        }
        let whole: WholeSizePx = self.memory.size;
        // A new texture has nothing of the memory yet.
        let (rows, width_px): (Rows, u32) = if is_first { (Rows { first: 0, count: whole.h }, whole.w) } else { (drawn.rows, drawn.size.width_px) };
        // Another program says these numbers.
        let first: u32 = rows.first.min(whole.h);
        let count: u32 = rows.count.min(whole.h - first);
        let width: u32 = width_px.min(whole.w);
        let Some(texture) = texture.as_ref().filter(|_| count > 0 && width > 0) else { return };
        let row_bytes: usize = self.memory.row_bytes();
        // SAFETY: the guest said `Drawn` and waits for `Free`.
        let bytes: &[u8] = unsafe { &self.memory.read()[first as usize * row_bytes..(first + count) as usize * row_bytes] };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: first, z: 0 }, aspect: wgpu::TextureAspect::All },
            bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_bytes as u32), rows_per_image: None },
            wgpu::Extent3d { width, height: count, depth_or_array_layers: 1 },
        );
        // Without it the rows stay in memory until this program draws a frame,
        // picture after picture: a minimized window draws none.
        self.queue.submit([]);
    }
}

impl MemoryPicture {
    /// Test instrument: the pixels of `drawn`, red first. While the guest does
    /// not draw.
    pub(crate) fn debug_read(&self, drawn: &Drawn) -> Vec<u8> {
        let row_bytes: usize = self.memory.row_bytes();
        let used: usize = drawn.size.width_px as usize * BYTES_PER_PIXEL;
        // SAFETY: the guest was asked for nothing new.
        let bytes: &[u8] = unsafe { self.memory.read() };
        let mut pixels: Vec<u8> = bytes.chunks_exact(row_bytes).take(drawn.size.height_px as usize).flat_map(|row| &row[..used]).copied().collect();
        if drawn.order == ByteOrder::Bgra {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        pixels
    }
}

#[cfg(not(windows))]
impl Drop for MemoryPicture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// The guest's side: the texture it draws into, and the way back from it.
pub(crate) struct MemoryDrawing {
    memory: SharedMemory,
    texture: wgpu::Texture,
    /// Takes the picture from the GPU.
    buffer: wgpu::Buffer,
}

impl MemoryDrawing {
    /// Opens the outer program's `file`, for pictures of `size` drawn in
    /// `format`.
    pub(crate) fn open(device: &wgpu::Device, file: &Path, size: WholeSizePx, format: wgpu::TextureFormat) -> io::Result<MemoryDrawing> {
        let memory: SharedMemory = SharedMemory::open(file, size)?;
        let texture: wgpu::Texture = new_texture(device, "the picture for the outer program", size, format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let buffer: wgpu::Buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("the picture for the outer program"), size: padded_row_bytes(size.w) as u64 * size.h as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        Ok(MemoryDrawing { memory, texture, buffer })
    }

    pub(crate) fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Has the GPU copy the picture out once it is drawn.
    pub(crate) fn copy_out(&self, encoder: &mut wgpu::CommandEncoder, size: WholeSizePx) {
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &self.buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded_row_bytes(self.memory.size.w)), rows_per_image: None } },
            wgpu::Extent3d { width: size.w, height: size.h, depth_or_array_layers: 1 },
        );
    }

    /// Waits for the GPU and writes the rows that changed into the memory.
    ///
    /// WARNING: takes as long as the GPU draws, and 1 to 5 ms for the way
    /// back of a large picture.
    ///
    /// Returns those rows: from the first that changed to the last.
    pub(crate) fn hand_over(&self, device: &wgpu::Device, size: GuestSize) -> Rows {
        let slice: wgpu::BufferSlice<'_> = self.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        crate::gpu_wait::wait_for_gpu(device, "the picture for the outer program");
        let rows: Rows = match slice.get_mapped_range() {
            Ok(drawn) => {
                // SAFETY: the outer program said `Free`, or has not had it yet.
                let shared: &mut [u8] = unsafe { self.memory.write() };
                write_changed_rows(&drawn, padded_row_bytes(self.memory.size.w) as usize, shared, self.memory.row_bytes(), size.size_px())
            }
            Err(why) => {
                log::warn!("TURBODOT_INSIDE the picture could not be read back: {why}");
                Rows::default()
            }
        };
        self.buffer.unmap();
        rows
    }
}

/// Copies the rows of `drawn` that differ from those of `shared`, with all rows
/// between the first and the last such one. Each side has rows of its own
/// length in bytes, of which the first `size.w` pixels count.
fn write_changed_rows(drawn: &[u8], drawn_row_bytes: usize, shared: &mut [u8], shared_row_bytes: usize, size: WholeSizePx) -> Rows {
    let used: usize = size.w as usize * BYTES_PER_PIXEL;
    let row_of_drawn = |row: usize| &drawn[row * drawn_row_bytes..][..used];
    let has_changed = |row: usize, shared: &[u8]| row_of_drawn(row) != &shared[row * shared_row_bytes..][..used];
    let height: usize = size.h as usize;
    let Some(first) = (0..height).find(|row| has_changed(*row, shared)) else { return Rows::default() };
    let last: usize = (first..height).rev().find(|row| has_changed(*row, shared)).unwrap_or(first);
    for row in first..=last {
        shared[row * shared_row_bytes..][..used].copy_from_slice(row_of_drawn(row));
    }
    Rows { first: first as u32, count: (last - first + 1) as u32 }
}

/// The bytes from one row to the next as a GPU copies them.
fn padded_row_bytes(width: u32) -> u32 {
    (width * BYTES_PER_PIXEL as u32).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

fn new_texture(device: &wgpu::Device, label: &str, size: WholeSizePx, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: size.w, height: size.h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None })
}

/// Where a file is memory and no disk work, if the OS has such a place.
fn folder_in_memory() -> PathBuf {
    let linux: &Path = Path::new("/dev/shm");
    if cfg!(target_os = "linux") && linux.is_dir() { linux.to_path_buf() } else { std::env::temp_dir() }
}

/// A new file for this person alone. On Windows it stays in memory while there
/// is room, and is gone with the last program that has it open, so that no
/// crash leaves one behind.
fn new_file(path: &Path) -> io::Result<File> {
    let mut options: std::fs::OpenOptions = File::options();
    options.read(true).write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        /// Windows' own names and numbers for the two.
        const FILE_ATTRIBUTE_TEMPORARY: u32 = 0x100;
        const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
        options.attributes(FILE_ATTRIBUTE_TEMPORARY).custom_flags(FILE_FLAG_DELETE_ON_CLOSE);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of 2 x 4 pixels in rows of 12 bytes, and one of the same size
    /// in memory whose rows are 16 bytes long: the rows from the first change
    /// to the last are copied, and nothing past the picture's right edge.
    #[test]
    fn only_the_rows_from_the_first_change_to_the_last_are_written() {
        let size: WholeSizePx = WholeSizePx::new(2, 4);
        let mut drawn: Vec<u8> = vec![7; 4 * 12];
        let mut shared: Vec<u8> = vec![7; 4 * 16];
        assert_eq!(write_changed_rows(&drawn, 12, &mut shared, 16, size), Rows::default(), "nothing changed");
        drawn[12] = 1;
        drawn[2 * 12 + 7] = 2;
        drawn[3 * 12 + 9] = 3; // past the right edge
        assert_eq!(write_changed_rows(&drawn, 12, &mut shared, 16, size), Rows { first: 1, count: 2 });
        assert_eq!((shared[16], shared[2 * 16 + 7]), (1, 2));
        assert_eq!(shared.iter().filter(|byte| **byte != 7).count(), 2, "nothing else is written");
        assert_eq!(write_changed_rows(&drawn, 12, &mut shared, 16, size), Rows::default(), "both are the same now");
    }
}
