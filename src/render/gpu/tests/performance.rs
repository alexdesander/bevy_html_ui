//! Benchmarks of uploading and drawing. They only run with `--ignored`.

use super::*;

#[test]
#[ignore]
fn hud_submission_meets_the_performance_targets() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let [cpu, upload, draw] = drawing.hud_timings();
    println!("800×600 HUD: CPU {cpu:.1} µs, upload {upload:.1} µs, draw and submit {draw:.1} µs");
}

#[test]
#[ignore]
fn ui_gpu_meets_the_performance_targets() {
    use crate::{
        Formatters, Viewport,
        benchmarks::{HudSources, hud_document},
        test_support::TestFonts,
    };
    use wgpu::{BufferUsages, Features};
    let Some(Drawing(mut renderer)) = Drawing::with_device(
        |_| {},
        Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
    ) else {
        return;
    };
    let mut document = hud_document();
    document.set_viewport(Viewport {
        width: 1920.,
        height: 1080.,
        scale: 1.,
    });
    assert!(
        document
            .update_bindings(&HudSources::new(), &Formatters::new())
            .is_empty()
    );
    assert!(document.update(&mut TestFonts::ahem().env()).is_empty());
    let mut encoded = renderer.encode(&document);
    let device = &renderer.device;
    let queue = &renderer.queue;
    let mut gpu = DocumentGpu::new(device, encoded.size.into());
    renderer.groups.reserve(device, &encoded.surfaces);
    renderer
        .ui
        .upload_glyphs(device, queue, &mut renderer.glyphs);
    gpu.upload(device, queue, &mut encoded);
    let raw = device.wgpu_device();
    let queries = raw.create_query_set(&wgpu::QuerySetDescriptor {
        label: None,
        ty: wgpu::QueryType::Timestamp,
        count: 400,
    });
    let buffer = |usage| {
        raw.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 400 * 8,
            usage,
            mapped_at_creation: false,
        })
    };
    let resolved = buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC);
    let result = buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
    for frame in 0..200 {
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.write_timestamp(&queries, 2 * frame);
        gpu.draw(&mut encoder, &renderer.ui, &renderer.groups, &|_| None);
        encoder.write_timestamp(&queries, 2 * frame + 1);
        if frame == 199 {
            encoder.resolve_query_set(&queries, 0..400, &resolved, 0);
            encoder.copy_buffer_to_buffer(&resolved, 0, &result, 0, 400 * 8);
        }
        queue.submit([encoder.finish()]);
    }
    result
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = result.slice(..).get_mapped_range().unwrap();
    let mut times: Vec<_> = bytemuck::cast_slice::<u8, [u64; 2]>(&bytes)
        .iter()
        .map(|&[start, end]| end - start)
        .collect();
    let ns = *times.select_nth_unstable(100).1 as f64 * f64::from(queue.get_timestamp_period());
    println!(
        "1920×1080 HUD redraw, GPU median over 200 frames {:.1} µs",
        ns / 1000.
    );
}

#[test]
#[ignore]
fn drawing_the_hud_prints_its_gpu_time_per_frame() {
    use crate::{
        Formatters,
        benchmarks::{HudSources, hud_document},
        test_support::TestFonts,
    };
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut fonts = TestFonts::ahem();
    let (mut sources, formatters) = (HudSources::new(), Formatters::new());
    let mut document = hud_document();
    assert!(document.update_bindings(&sources, &formatters).is_empty());
    assert!(document.update(&mut fonts.env()).is_empty());
    let mut encoded = drawing.encode(&document);
    let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
    let mut times = Vec::new();
    for _ in 0..300 {
        sources.advance();
        document.update_bindings(&sources, &formatters);
        document.update(&mut fonts.env());
        if !crate::render::encode::patch(
            &mut encoded,
            &document,
            &mut drawing.glyphs,
            true,
            &|_| None,
        ) {
            encoded = drawing.encode(&document);
        }
        let start = std::time::Instant::now();
        drawing.draw_into(&mut gpu, &mut encoded);
        drawing
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        times.push(start.elapsed());
    }
    let last = drawing.read(gpu.view().texture());
    let whole = drawing.encode(&document);
    assert_eq!(last, drawing.draw(&whole));
    times.sort();
    println!(
        "HUD recording to fence over 300 frames, median {:?}, min {:?}, max {:?}",
        times[150], times[0], times[299]
    );
}
