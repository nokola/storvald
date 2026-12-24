//! Pictures that are textures both programs have open, through Direct3D 12:
//! what the guest's GPU drew, the outer program's GPU reads, with no copy.
//!
//! Neither GPU queue touches a texture the other one still uses. Two fences
//! say when it is free: the guest raises `drawn` after each picture, the outer
//! program raises `read` when it let one go.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use wgpu::hal::api::Dx12;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_FENCE_FLAG_SHARED, D3D12_HEAP_FLAG_SHARED, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
    D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS, D3D12_RESOURCE_STATE_COMMON, D3D12_TEXTURE_LAYOUT_UNKNOWN, ID3D12Device, ID3D12DeviceChild, ID3D12Fence, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{HSTRING, Interface};

use gogo_ui::WholeSizePx;

/// The format of every shared texture: the one a window has on Direct3D 12, so
/// that a guest's pipelines serve both.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// How many a set has: one the outer program shows, one that waits to be
/// shown, one the guest draws.
pub(crate) const COUNT: usize = 3;

/// The longest the outer program waits for the guest's GPU to finish one
/// picture: longer than any frame, shorter than a person takes a guest for
/// hung.
const LONGEST_DRAW: Duration = Duration::from_secs(2);

/// All a program may do with what it opens (Windows' `GENERIC_ALL`).
const EVERY_RIGHT: u32 = 0x1000_0000;

/// What a fence reads once a program that had it open is gone.
const PROGRAM_IS_GONE: u64 = u64::MAX;

/// A set of shared textures, as one of the two programs has it.
pub(crate) struct SharedTextures {
    pub(crate) textures: Vec<wgpu::Texture>,
    /// Raised by the guest's GPU after each picture.
    drawn: ID3D12Fence,
    /// Raised by the outer program's GPU after its last read of one.
    read: ID3D12Fence,
    /// The one of the two this program raises, and the value it raised it to
    /// last.
    own: ID3D12Fence,
    raised: AtomicU64,
    /// Windows sets it when a fence is reached.
    reached: OpenHandle,
    /// Keep the names alive for as long as the outer program has the set.
    _named: Vec<OpenHandle>,
}

impl SharedTextures {
    /// The outer program makes a set of `size`, to be opened by `name`.
    ///
    /// Returns why Direct3D refused; `None` when `device` is not on it.
    pub(crate) fn make(device: &wgpu::Device, name: &str, size: WholeSizePx) -> Option<Result<SharedTextures, String>> {
        let raw: ID3D12Device = raw_device(device)?;
        Some(Self::make_on(device, &raw, name, size).map_err(|why| why.to_string()))
    }

    fn make_on(device: &wgpu::Device, raw: &ID3D12Device, name: &str, size: WholeSizePx) -> windows::core::Result<SharedTextures> {
        let mut named: Vec<OpenHandle> = Vec::new();
        let mut textures: Vec<wgpu::Texture> = Vec::new();
        for picture in 0..COUNT {
            let resource: ID3D12Resource = new_texture(raw, size)?;
            named.push(share(raw, &resource, &texture_name(name, picture))?);
            textures.push(wrap(device, resource, size, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC));
        }
        // SAFETY: makes two objects of the device, with no pointer of ours.
        let (drawn, read): (ID3D12Fence, ID3D12Fence) = unsafe { (raw.CreateFence(0, D3D12_FENCE_FLAG_SHARED)?, raw.CreateFence(0, D3D12_FENCE_FLAG_SHARED)?) };
        named.push(share(raw, &drawn, &drawn_name(name))?);
        named.push(share(raw, &read, &read_name(name))?);
        Ok(SharedTextures { textures, own: read.clone(), drawn, read, raised: AtomicU64::new(0), reached: new_event()?, _named: named })
    }

    /// The guest opens the set the outer program made as `name`.
    ///
    /// Returns why it cannot: its GPU is another one, as a rule.
    pub(crate) fn open(device: &wgpu::Device, name: &str, size: WholeSizePx) -> Result<SharedTextures, String> {
        let raw: ID3D12Device = raw_device(device).ok_or("this program does not draw with Direct3D 12")?;
        let open = || -> windows::core::Result<SharedTextures> {
            let mut textures: Vec<wgpu::Texture> = Vec::new();
            for picture in 0..COUNT {
                textures.push(wrap(device, open_named(&raw, &texture_name(name, picture))?, size, wgpu::TextureUsages::RENDER_ATTACHMENT));
            }
            let drawn: ID3D12Fence = open_named(&raw, &drawn_name(name))?;
            Ok(SharedTextures { textures, own: drawn.clone(), drawn, read: open_named(&raw, &read_name(name))?, raised: AtomicU64::new(0), reached: new_event()?, _named: Vec::new() })
        };
        open().map_err(|why| why.to_string())
    }

    /// The guest: its next submit to `queue` draws a picture the outer program
    /// let go with `read_until`, and raises the guest's fence when that is done.
    ///
    /// Returns the value the fence is raised to.
    pub(crate) fn draw_with_next_submit(&self, queue: &wgpu::Queue, read_until: u64) -> u64 {
        let value: u64 = self.raised.fetch_add(1, Ordering::Relaxed) + 1;
        // SAFETY: the queue is wgpu's own; it gets a wait and a signal for its
        // next submit, and nothing of it is kept.
        if let Some(queue) = unsafe { queue.as_hal::<Dx12>() } {
            if read_until > 0 {
                queue.add_wait_fence(self.read.clone(), read_until);
            }
            queue.add_signal_fence(self.own.clone(), value);
        }
        value
    }

    /// The outer program, on a thread that may wait: until the guest's GPU has
    /// raised its fence to `value`, `LONGEST_DRAW` at most.
    ///
    /// Needed on the CPU, before the outer program's GPU hears of the picture:
    /// a GPU queue that waits for the fence of a program that hangs would hang
    /// with it.
    ///
    /// Returns whether the picture is there to read.
    pub(crate) fn wait_until_drawn(&self, value: u64) -> bool {
        let reached: u64 = self.wait_for(&self.drawn, value, LONGEST_DRAW);
        reached >= value && reached != PROGRAM_IS_GONE
    }

    /// Waits until `fence` is at `value`, `longest` at most.
    ///
    /// Returns where it is then.
    fn wait_for(&self, fence: &ID3D12Fence, value: u64, longest: Duration) -> u64 {
        // SAFETY: the fence and the event live as long as `self`.
        unsafe {
            if fence.GetCompletedValue() < value && fence.SetEventOnCompletion(value, self.reached.0).is_ok() {
                WaitForSingleObject(self.reached.0, longest.as_millis() as u32);
            }
            fence.GetCompletedValue()
        }
    }

    /// The outer program reads a picture no more: all it has submitted to its
    /// queue so far is the last that does.
    ///
    /// Returns the value its fence is raised to after that.
    pub(crate) fn let_go(&self, queue: &wgpu::Queue) -> u64 {
        let value: u64 = self.raised.fetch_add(1, Ordering::Relaxed) + 1;
        // SAFETY: the queue is wgpu's own; a signal behind its submits changes
        // nothing for them.
        let is_raised: bool = unsafe { queue.as_hal::<Dx12>().is_some_and(|queue| queue.as_raw().Signal(&self.own, value).is_ok()) };
        if is_raised { value } else { 0 }
    }
}

impl Drop for SharedTextures {
    /// Waits for this program's own GPU, a frame at most as a rule: it may
    /// still have a signal of the fence before it, and Direct3D keeps no fence
    /// alive for that.
    fn drop(&mut self) {
        self.wait_for(&self.own, self.raised.load(Ordering::Relaxed), Duration::from_secs(1));
    }
}

fn texture_name(set: &str, picture: usize) -> String {
    format!("{set}-{picture}")
}

fn drawn_name(set: &str) -> String {
    format!("{set}-drawn")
}

fn read_name(set: &str) -> String {
    format!("{set}-read")
}

/// `None` when `device` is not on Direct3D 12.
fn raw_device(device: &wgpu::Device) -> Option<ID3D12Device> {
    // SAFETY: a counted reference to the device is taken, nothing more.
    unsafe { device.as_hal::<Dx12>() }.map(|device| device.raw_device().clone())
}

/// A texture both programs' GPU queues may use with no state to agree on
/// (`ALLOW_SIMULTANEOUS_ACCESS`): wgpu knows the state its own program left it
/// in and nothing of the other one's.
fn new_texture(raw: &ID3D12Device, size: WholeSizePx) -> windows::core::Result<ID3D12Resource> {
    let heap: D3D12_HEAP_PROPERTIES = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let texture: D3D12_RESOURCE_DESC = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Alignment: 0,
        Width: size.w as u64,
        Height: size.h,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: both descriptions are read during the call alone.
    unsafe { raw.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_SHARED, &texture, D3D12_RESOURCE_STATE_COMMON, None, &mut made)? };
    Ok(made.expect("a call that succeeds gives the texture"))
}

/// `resource`, of `size` and `FORMAT`, as a texture of `device`.
fn wrap(device: &wgpu::Device, resource: ID3D12Resource, size: WholeSizePx, usage: wgpu::TextureUsages) -> wgpu::Texture {
    let extent: wgpu::Extent3d = wgpu::Extent3d { width: size.w, height: size.h, depth_or_array_layers: 1 };
    let texture: wgpu::TextureDescriptor<'_> = wgpu::TextureDescriptor { label: Some("a picture of two programs"), size: extent, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage, view_formats: &[], texture_binding_view_dimension: None };
    // SAFETY: `resource` is of this device and as described. It holds zeros
    // or a picture, so wgpu need not clear it.
    unsafe {
        let raw = wgpu::hal::dx12::Device::texture_from_raw(resource, FORMAT, wgpu::TextureDimension::D2, extent, 1, 1, None);
        device.create_texture_from_hal::<Dx12>(raw, &texture, wgpu::TextureUses::UNINITIALIZED, true)
    }
}

/// Gives `object` a name other programs of this person open it by, for as long
/// as the handle is open.
fn share(raw: &ID3D12Device, object: &impl Interface, name: &str) -> windows::core::Result<OpenHandle> {
    let object: ID3D12DeviceChild = object.cast()?;
    // SAFETY: `object` is of this device; the name is read during the call.
    unsafe { raw.CreateSharedHandle(&object, None, EVERY_RIGHT, &HSTRING::from(name)) }.map(OpenHandle)
}

fn open_named<T: Interface>(raw: &ID3D12Device, name: &str) -> windows::core::Result<T> {
    let mut opened: Option<T> = None;
    // SAFETY: the handle is open until the end of the call that reads it.
    unsafe {
        let handle: OpenHandle = OpenHandle(raw.OpenSharedHandleByName(&HSTRING::from(name), EVERY_RIGHT)?);
        raw.OpenSharedHandle(handle.0, &mut opened)?;
    }
    Ok(opened.expect("a call that succeeds gives the object"))
}

/// An event that goes back to "not set" once a thread waited for it.
fn new_event() -> windows::core::Result<OpenHandle> {
    // SAFETY: an event with no name and no rights of its own.
    unsafe { CreateEventW(None, false, false, None) }.map(OpenHandle)
}

/// A handle of Windows that is closed with it.
struct OpenHandle(HANDLE);

// SAFETY: Windows lets any thread use and close a handle.
unsafe impl Send for OpenHandle {}
unsafe impl Sync for OpenHandle {}

impl Drop for OpenHandle {
    fn drop(&mut self) {
        // SAFETY: open until here, and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
