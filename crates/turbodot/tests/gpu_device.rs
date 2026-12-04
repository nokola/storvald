//! The device a program asks a GPU for, and the check of its own texture
//! formats.
#![cfg(feature = "gpu")]

use turbodot::gpu_start::{FormatNeed, check_formats, device_descriptor};
use turbodot::wgpu;

/// Run them with
///
///     cargo test -p turbodot -- --include-ignored
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_gpu_gets_its_adapter_s_own_limits_and_memory_in_small_blocks() {
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    assert_eq!(gpu.device.limits(), gpu.adapter.limits(), "the adapter's own limits, not wgpu's defaults");
    let asked: wgpu::DeviceDescriptor<'static> = device_descriptor(&gpu.adapter, wgpu::Features::empty());
    assert!(matches!(asked.memory_hints, wgpu::MemoryHints::MemoryUsage), "memory in small blocks");
    assert_eq!(asked.required_features, wgpu::Features::empty());
}

#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_format_the_gpu_cannot_blend_or_filter_is_named() {
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let drawn_blended_filtered = wgpu::TextureFormatFeatureFlags::BLENDABLE | wgpu::TextureFormatFeatureFlags::FILTERABLE;
    let colors: FormatNeed = FormatNeed { what: "colors", format: wgpu::TextureFormat::Rgba8Unorm, usages: wgpu::TextureUsages::RENDER_ATTACHMENT, flags: drawn_blended_filtered };
    assert_eq!(check_formats(&gpu.adapter, &[colors]), Ok(()), "every GPU draws, blends and filters Rgba8Unorm");
    // No GPU blends or filters an integer format.
    let ids: FormatNeed = FormatNeed { what: "ids", format: wgpu::TextureFormat::R32Uint, usages: wgpu::TextureUsages::empty(), flags: drawn_blended_filtered };
    let why: String = check_formats(&gpu.adapter, &[colors, ids]).expect_err("an integer format is refused");
    assert!(why.starts_with("the ids format R32Uint cannot be used on this GPU: missing blending, linear filtering ("), "{why}");
}
