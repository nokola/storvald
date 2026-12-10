//! GPU start: which wgpu backends to ask for, and which Vulkan drivers not
//! to trust.
//!
//! Needed because a bad Vulkan driver reports no error: program draws a
//! full frame and phone shows random pixels, or driver crashes program at
//! every launch. Such a phone draws right on OpenGL.
//!
//! - [`instance`]: wgpu instance on named backends.
//! - [`device_descriptor`]: device to ask a GPU for. [`check_formats`]:
//!   whether a GPU can draw with program's own texture formats.
//! - [`GpuDriver`], [`known_bad_driver`]: Vulkan drivers known bad, told
//!   before the Vulkan device exists.
//! - [`adapter_line`], [`capability_line`], [`backend_name`]: GPU in
//!   words, for a log and for a user.

/// Whether wgpu's GL backend makes its debug calls: names of passes,
/// buffers, textures and shaders handed to the driver.
///
/// Needed because one GL driver crashed while copying such a name (Samsung
/// Galaxy S9, Adreno 630 driver v57, Android 10): it reads the name until
/// a zero byte, past the length it was given. Names show only in a GPU
/// capture tool, so a store build turns them off. Same GPU job counts
/// with them off (measured).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlDebugCalls {
    On,
    Off,
}

/// wgpu instance on `backends`. `None`: backend named by `WGPU_BACKEND`
/// (`WGPU_BACKEND=gl cargo test` runs a GPU suite on wgpu's GL backend on a
/// PC), else every backend built in.
///
/// Android GL, debug build: asks for a debug context first, and once more
/// without when GL then lists no adapter. Needed because one EGL 1.4
/// driver lists `KHR_create_context` yet answers the debug bit with
/// `BAD_ATTRIBUTE` (OnePlus A0001, Adreno 330); wgpu-hal retries only over
/// robustness levels, so the whole GL backend comes up empty and program
/// would show nothing. Release build never asks. Validation stays on.
///
/// wgpu's check of indirect draw and dispatch calls is off
/// (`InstanceFlags::VALIDATION_INDIRECT_CALL`). Needed because wgpu
/// compiles two shaders for that check each time a device is made, 23 ms
/// of every start on Direct3D 12, and the engine makes no indirect call.
///
/// WARNING: an app that draws or dispatches with an indirect buffer gets
/// no check of that buffer's numbers, and on Direct3D 12 its shaders
/// read `vertex_index` and `instance_index` without the buffer's first
/// vertex and first instance.
pub fn instance(backends: Option<wgpu::Backends>, gl_debug_calls: GlDebugCalls) -> wgpu::Instance {
    let backends: Option<wgpu::Backends> = backends.or_else(wgpu::Backends::from_env);
    let describe = |flags: Option<wgpu::InstanceFlags>| {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        if let Some(b) = backends {
            desc.backends = b;
        }
        if let Some(f) = flags {
            desc.flags = f;
        }
        desc.flags -= wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL;
        if gl_debug_calls == GlDebugCalls::Off {
            desc.backend_options.gl.debug_fns = wgpu::GlDebugFns::Disabled;
        }
        desc
    };
    let first = describe(None);
    let (wants_gl, flags) = (first.backends.contains(wgpu::Backends::GL), first.flags);
    let instance = wgpu::Instance::new(first);
    if cfg!(target_os = "android") && wants_gl && flags.contains(wgpu::InstanceFlags::DEBUG) && pollster::block_on(instance.enumerate_adapters(wgpu::Backends::GL)).is_empty() {
        log::warn!("TURBODOT_GPU GL came up empty with a debug context: once more without InstanceFlags::DEBUG");
        return wgpu::Instance::new(describe(Some(flags - wgpu::InstanceFlags::DEBUG)));
    }
    instance
}

/// Adapter's downlevel picture in one log line: downlevel flags NOT set,
/// shader model, and limits a renderer's choices turn on.
///
/// Needed so a gap on an old GPU class names itself in the start log, in
/// place of a pipeline that never builds and says nothing.
pub fn capability_line(adapter: &wgpu::Adapter) -> String {
    let caps: wgpu::DownlevelCapabilities = adapter.get_downlevel_capabilities();
    let limits: wgpu::Limits = adapter.limits();
    let missing: wgpu::DownlevelFlags = wgpu::DownlevelFlags::all() - caps.flags;
    format!(
        "downlevel missing {:?}; shader model {:?}; vertex storage buffers {}; max uniform buffer binding {} B; max immediates {} B; features {:?}",
        missing, caps.shader_model, limits.max_storage_buffers_per_shader_stage, limits.max_uniform_buffer_binding_size, limits.max_immediate_size, adapter.features()
    )
}

/// Backend's name as a user reads it ("Vulkan", "GL").
///
/// Needed because wgpu's own spelling ("Gl") is not how anyone says it.
pub fn backend_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Gl => "GL",
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Dx12 => "DirectX 12",
        wgpu::Backend::BrowserWebGpu => "WebGPU",
        wgpu::Backend::Noop => "none",
    }
}

/// One line naming GPU, backend and driver, e.g. "PowerVR Rogue GE8320 /
/// 4112 / Vulkan / driver PowerVR Rogue Vulkan Driver 1.11@5425693".
///
/// Needed so a log line and a program's own report name the GPU and its
/// driver version alike.
pub fn adapter_line(adapter: &wgpu::Adapter) -> String {
    let info = adapter.get_info();
    format!("{} / {} / {:?} / driver {} {}", info.name, info.vendor, info.backend, info.driver, info.driver_info.lines().next().unwrap_or(""))
}

/// Device request a program makes of `adapter`: adapter's own limits, GPU
/// memory in small blocks, and the `features` program's own drawing needs
/// (`Features::empty()` for pages alone).
///
/// Needed because wgpu's default request asks for more than an OpenGL ES
/// 3.0 GPU has (8 storage buffers a shader stage, where such a GPU reports
/// 0), so that phone gets no device and shows nothing; and its default
/// memory hint reserves big blocks (192 MB on an RTX 4070 for 3.6 MB of
/// textures; on a phone, the "Graphics" line of its memory list).
///
/// A feature `adapter` lacks refuses the device at the request, named,
/// not at a first pipeline.
pub fn device_descriptor(adapter: &wgpu::Adapter, features: wgpu::Features) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor { label: Some("turbodot"), required_features: features, required_limits: adapter.limits(), memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() }
}

/// A texture format program draws with, and what it needs a GPU to do
/// with it: `usages` (`RENDER_ATTACHMENT` to draw into it) and `flags`
/// (`BLENDABLE`, `FILTERABLE`).
#[derive(Clone, Copy, Debug)]
pub struct FormatNeed {
    /// What program calls it, for the line that refuses a GPU: "canvas".
    pub what: &'static str,
    pub format: wgpu::TextureFormat,
    pub usages: wgpu::TextureUsages,
    pub flags: wgpu::TextureFormatFeatureFlags,
}

/// Checks that `adapter` can do with each format what `needs` asks.
///
/// Needed so a GPU that cannot is refused at start, in one line naming
/// what is missing, and not shown as a black picture where program's own
/// texture should be. On OpenGL ES 3.0, drawing into a 16-bit float
/// format is an extension (`EXT_color_buffer_half_float`) a driver may
/// lack.
///
/// Returns the first format with something missing, in words, with
/// [`adapter_line`].
pub fn check_formats(adapter: &wgpu::Adapter, needs: &[FormatNeed]) -> Result<(), String> {
    for need in needs {
        let missing: Vec<String> = missing_words(adapter.get_texture_format_features(need.format), need);
        if !missing.is_empty() {
            return Err(format!("the {} format {:?} cannot be used on this GPU: missing {} ({})", need.what, need.format, missing.join(", "), adapter_line(adapter)));
        }
    }
    Ok(())
}

/// What `features` lacks of `need`, in words.
fn missing_words(features: wgpu::TextureFormatFeatures, need: &FormatNeed) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let usages: wgpu::TextureUsages = need.usages - features.allowed_usages;
    if usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT) {
        let half_float: bool = matches!(need.format, wgpu::TextureFormat::R16Float | wgpu::TextureFormat::Rg16Float | wgpu::TextureFormat::Rgba16Float);
        words.push(if half_float { "drawing into it (OpenGL ES: EXT_color_buffer_half_float)" } else { "drawing into it" }.to_string());
    }
    let other_usages: wgpu::TextureUsages = usages - wgpu::TextureUsages::RENDER_ATTACHMENT;
    if !other_usages.is_empty() {
        words.push(format!("{other_usages:?}"));
    }
    let flags: wgpu::TextureFormatFeatureFlags = need.flags - features.flags;
    if flags.contains(wgpu::TextureFormatFeatureFlags::BLENDABLE) {
        words.push("blending".to_string());
    }
    if flags.contains(wgpu::TextureFormatFeatureFlags::FILTERABLE) {
        words.push("linear filtering".to_string());
    }
    let other_flags: wgpu::TextureFormatFeatureFlags = flags - (wgpu::TextureFormatFeatureFlags::BLENDABLE | wgpu::TextureFormatFeatureFlags::FILTERABLE);
    if !other_flags.is_empty() {
        words.push(format!("{other_flags:?}"));
    }
    words
}

/// What a rule may ask of a GPU: what its driver says about itself, and
/// which backend program is on.
///
/// Own type (not `wgpu::AdapterInfo`) so a rule is tested with no GPU.
/// Borrows adapter's strings: making one allocates nothing. Rules match
/// words in the case drivers write them.
#[derive(Clone, Copy, Debug)]
pub struct GpuDriver<'a> {
    /// GPU name, e.g. "PowerVR Rogue GE8320", "Adreno (TM) 750".
    pub name: &'a str,
    /// Driver name, e.g. "PowerVR Rogue Vulkan Driver".
    pub driver: &'a str,
    /// Driver version words, e.g. "1.11@5425693".
    pub driver_info: &'a str,
    /// PCI vendor id of GPU maker, e.g. 0x1010 for Imagination.
    pub vendor: u32,
    /// Maker's own id for a GPU model.
    pub device: u32,
    /// `None` off Vulkan, or when driver's own numbers cannot be read: a
    /// rule that needs them then does NOT match (that phone keeps Vulkan).
    pub vulkan: Option<VulkanNumbers>,
    pub backend: wgpu::Backend,
}

/// Two numbers only the Vulkan driver itself reports
/// (`VkPhysicalDeviceProperties`); `wgpu::AdapterInfo` carries neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VulkanNumbers {
    /// Vulkan version driver implements, (major, minor).
    pub api_version: (u32, u32),
    /// `driverVersion`, packed GPU maker's own way: comparable only within
    /// one maker.
    pub driver_version: u32,
}

impl<'a> GpuDriver<'a> {
    /// `info`: `adapter.get_info()`, kept by caller so words can be
    /// borrowed.
    pub fn from_adapter(adapter: &wgpu::Adapter, info: &'a wgpu::AdapterInfo) -> GpuDriver<'a> {
        GpuDriver { name: &info.name, driver: &info.driver, driver_info: &info.driver_info, vendor: info.vendor, device: info.device, vulkan: vulkan_numbers(adapter, info.backend), backend: info.backend }
    }
}

#[cfg(any(windows, target_os = "android", target_os = "linux"))]
fn vulkan_numbers(adapter: &wgpu::Adapter, backend: wgpu::Backend) -> Option<VulkanNumbers> {
    if backend != wgpu::Backend::Vulkan {
        return None;
    }
    // SAFETY: reads a copy of the properties wgpu already fetched; nothing
    // of the adapter is destroyed or kept.
    let raw = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let properties = raw.physical_device_capabilities().properties();
    let api: u32 = properties.api_version;
    // VK_API_VERSION_MAJOR / VK_API_VERSION_MINOR.
    Some(VulkanNumbers { api_version: ((api >> 22) & 0x7F, (api >> 12) & 0x3FF), driver_version: properties.driver_version })
}

#[cfg(not(any(windows, target_os = "android", target_os = "linux")))]
fn vulkan_numbers(_adapter: &wgpu::Adapter, _backend: wgpu::Backend) -> Option<VulkanNumbers> {
    None
}

/// Why a Vulkan driver is on the known-bad list: one rule each of Flutter
/// Impeller's `DriverInfoVK::IsKnownBadDriver`
/// (impeller/renderer/backend/vulkan/driver_info_vk.cc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownBad {
    Pixel10OldDriver,
    AdrenoUpTo650,
    Huawei,
    SamsungFirstXclipse,
    PowerVrBeforeCxt,
}

impl KnownBad {
    /// For a log line and a report.
    pub fn why(self) -> &'static str {
        match self {
            KnownBad::Pixel10OldDriver => "a Pixel 10 PowerVR driver older than 25.1",
            KnownBad::AdrenoUpTo650 => "an Adreno 650 or older, where Flutter needs Vulkan workarounds (flutter/flutter#178285, #178498)",
            KnownBad::Huawei => "a Huawei Maleoon GPU (flutter/flutter#156623)",
            KnownBad::SamsungFirstXclipse => "a first Samsung Xclipse GPU, told by Vulkan older than 1.3 (flutter/flutter#161334)",
            KnownBad::PowerVrBeforeCxt => "a PowerVR older than the CXT series: random pixels on screen (Nokia 3.1 Plus) or a crash in the driver at launch (Nokia C32)",
        }
    }
}

/// GPU makers a rule names, by PCI vendor id (Flutter's `IdentifyVendor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vendor {
    Qualcomm,
    ImgTec,
    Huawei,
    Samsung,
    Other,
}

impl Vendor {
    fn from_pci_id(vendor: u32) -> Vendor {
        match vendor {
            0x168C | 0x17CB | 0x1969 | 0x5143 => Vendor::Qualcomm,
            0x1010 => Vendor::ImgTec,
            0x19E5 => Vendor::Huawei,
            0x144D => Vendor::Samsung,
            _ => Vendor::Other,
        }
    }
}

/// Pixel 10's PowerVR, by device id (from ANGLE/Chromium, as Flutter has
/// it).
const PIXEL_10_DEVICE_ID: u32 = 0x71061212;

/// PowerVR 25.1@6794074: on this GPU `driverVersion` is driver's build
/// number.
const PIXEL_10_MIN_DRIVER_VERSION: u32 = 6794074;

/// An Adreno names itself "Adreno (TM) <model>".
const ADRENO_NAME_PREFIX: &str = "Adreno (TM) ";

/// Every Adreno model up to the 650, as Flutter lists them. Model not
/// here (newer, or unknown) keeps Vulkan.
const ADRENO_MODELS_UP_TO_650: &[&str] = &[
    "504", "505", "506", "508", "509", "510", "512", "530", "540", // 500s
    "605", "608", "610", "612", "613", "615", "616", "618", "619L", "619", "620", "630", "640", "642L", "642", "643L", "644", "650",
];

/// PowerVR series a name can be told by, and whether its Vulkan drivers
/// are good: CXT is the first good one. PowerVR named none of these (every
/// Rogue, e.g. "PowerVR Rogue GE8320") counts as older.
const POWERVR_SERIES: &[(&str, bool)] = &[("BXE", false), ("BXM", false), ("BXS", false), ("BXT", false), ("CXT", true), ("DXT", true)];

/// Whether this GPU's Vulkan driver is known bad: port of Flutter
/// Impeller's `DriverInfoVK::IsKnownBadDriver`, same rules in same order.
///
/// Needed because a bad driver shows a user random pixels or closes
/// program at every launch, and no test can run on it first: Nokia 3.1
/// Plus (PowerVR GE8320, driver 1.11@5425693, Android 10) draws right off
/// screen and noise on screen; Nokia C32 (GE8322, Android 13) crashes
/// inside `vkQueueSubmit` on first submit that draws. Phone on the list
/// starts on GL before the Vulkan device exists. Every other phone pays a
/// few integer and string compares, no allocation.
///
/// Vulkan only: GL is where such a phone is sent. Rule that needs
/// [`GpuDriver::vulkan`] does not match when it is `None`.
///
/// Returns which rule matched, or `None` for a driver to trust.
pub fn known_bad_driver(gpu: &GpuDriver) -> Option<KnownBad> {
    if gpu.backend != wgpu::Backend::Vulkan {
        return None;
    }
    let vendor: Vendor = Vendor::from_pci_id(gpu.vendor);
    if vendor == Vendor::ImgTec && gpu.device == PIXEL_10_DEVICE_ID && gpu.vulkan.is_some_and(|v| v.driver_version < PIXEL_10_MIN_DRIVER_VERSION) {
        return Some(KnownBad::Pixel10OldDriver);
    }
    if vendor == Vendor::Qualcomm && adreno_model(gpu.name).is_some_and(|model| ADRENO_MODELS_UP_TO_650.contains(&model)) {
        return Some(KnownBad::AdrenoUpTo650);
    }
    if vendor == Vendor::Huawei {
        return Some(KnownBad::Huawei);
    }
    if vendor == Vendor::Samsung {
        // Every Xclipse reports the same driver version, so Flutter tells
        // the first one by its Vulkan version.
        return gpu.vulkan.is_some_and(|v| v.api_version < (1, 3)).then_some(KnownBad::SamsungFirstXclipse);
    }
    if vendor == Vendor::ImgTec && !powervr_has_good_vulkan(gpu.name) {
        return Some(KnownBad::PowerVrBeforeCxt);
    }
    None
}

/// Words after "Adreno (TM) ", e.g. "650"; `None` for a name of another
/// shape.
fn adreno_model(name: &str) -> Option<&str> {
    let at: usize = name.find(ADRENO_NAME_PREFIX)?;
    Some(&name[at + ADRENO_NAME_PREFIX.len()..])
}

/// First series word of [`POWERVR_SERIES`] in the name decides, as in
/// Flutter's `GetPowerVRVersion`.
fn powervr_has_good_vulkan(name: &str) -> bool {
    POWERVR_SERIES.iter().find(|(series, _)| name.contains(series)).is_some_and(|(_, good)| *good)
}

/// Whether this GL driver takes window's next buffer inside
/// `eglMakeCurrent`: PowerVR does (`KEGLGetDrawableParameters` ->
/// `Surface::dequeueBuffer`); Mali and Adreno take it inside
/// `eglSwapBuffers`.
///
/// Needed because Android's own libEGL holds its display lock across
/// driver's `eglMakeCurrent`. When SurfaceFlinger is late releasing a
/// buffer, program's present waits inside that lock, and any other GL
/// user in the process (a WebView) waits for the lock behind it: phone
/// shows "isn't responding" (Galaxy A04e, PowerVR GE8320 on GL). Program
/// with a WebView has it drawn in software on such a driver.
///
/// On GL wgpu reads no maker id from Imagination's vendor string, so the
/// name decides too. Vulkan has no EGL: false there.
pub fn dequeues_inside_make_current(gpu: &GpuDriver) -> bool {
    gpu.backend == wgpu::Backend::Gl && (Vendor::from_pci_id(gpu.vendor) == Vendor::ImgTec || gpu.name.contains("PowerVR"))
}
