//! After `wait_for_gpu` a buffer map asked for before it is ready to read.
#![cfg(feature = "gpu")]

use std::sync::mpsc;

use turbodot::gpu_wait::wait_for_gpu;
use turbodot::wgpu;

/// Run it with
///
///     cargo test -p turbodot -- --include-ignored
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_map_asked_for_before_the_wait_is_ready_after_it() {
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let size: u64 = 256;
    let source = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("source"), size, usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    gpu.queue.write_buffer(&source, 0, &[7u8; 256]);
    let read = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("read"), size, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&source, 0, &read, 0, size);
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = mpsc::channel();
    read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    wait_for_gpu(&gpu.device, "test readback");
    rx.try_recv().expect("the map answered during the wait").expect("the map succeeded");
    let bytes: Vec<u8> = read.slice(..).get_mapped_range().expect("mapped").to_vec();
    assert!(bytes.iter().all(|b| *b == 7), "the copied bytes");
}
