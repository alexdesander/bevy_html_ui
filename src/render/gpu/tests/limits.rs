//! Documents that are too large for the device.

use super::*;

#[test]
fn the_last_complete_quad_draws_but_the_one_across_the_texture_limit_does_not() {
    let Some(mut drawing) = Drawing::with_limit(Some(1024)) else {
        return;
    };
    let mut gpu = DocumentGpu::new(&drawing.device, (3, 1).into());
    let mut encoded = Encoded {
        size: (3, 1),
        data: vec![0; 1024],
        ..Default::default()
    };
    let white = drawing.white_quad([0., 0., 1., 1.]);
    let tile = |encoded: &mut Encoded, x: f32| {
        let mut quad = white;
        quad.rect = [x, 0., x + 1., 1.];
        quad.flags = QuadInstance::TILED;
        quad.data = encoded.data.len() as u32;
        encoded
            .data
            .extend([x, 0., 1., 1., 0., 0.].map(f32::to_bits));
        encoded.quads.push(quad);
        encoded.batches = vec![Batch::Quads {
            range: 0..encoded.quads.len() as u32,
            image: None,
        }];
    };
    tile(&mut encoded, 0.);
    drawing.draw_into(&mut gpu, &mut encoded);
    let capacity = 1024 * 1024 * 4;
    encoded.data.resize(capacity - 10, 0);
    tile(&mut encoded, 1.);
    tile(&mut encoded, 2.);
    encoded.changes.quads.0.push(1..3);
    encoded
        .changes
        .data
        .0
        .push(capacity - 10..encoded.data.len());
    drawing.draw_into(&mut gpu, &mut encoded);
    // Both allocations grew. Only the two new instances and the last row need writes.
    assert_eq!(gpu.bytes, 2 * size_of::<QuadInstance>() + 1024 * 16);
    let image = drawing.read(gpu.view().texture());
    assert_eq!(image.at(0, 0), [255; 4]);
    assert_eq!(image.at(1, 0), [255; 4]);
    assert_eq!(image.at(2, 0), CLEAR);
}

#[test]
fn records_past_the_largest_texture_are_left_out_with_one_warning() {
    use crate::render::encode::TransformRecord;
    use crate::render::text::{BlockRecord, NO_CLIP, emit::rect_instance};
    use glam::{Mat2, Vec2};
    let Some(mut drawing) = Drawing::with_limit(Some(1024)) else {
        return;
    };
    let words = 1024 * 1024 * 4;
    // One record more of each table than a texture can hold.
    let (clips, transforms, blocks) = (words / 8, words / 12, words / 24);
    let moved = TransformRecord {
        forward: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        inverse: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    };
    let block = BlockRecord::screen(Vec2::new(6.0, 1.0), Vec2::ZERO, Mat2::IDENTITY);
    let mut quads = Vec::new();
    for x in 0..4_u32 {
        let mut quad = drawing.white_quad([x as f32, 0.0, x as f32 + 1.0, 1.0]);
        let past = x % 2;
        if x < 2 {
            quad.clip = clips as u32 - 1 + past;
        } else {
            quad.transform = transforms as u32 - 1 + past;
        }
        quads.push(quad);
    }
    let glyphs = [4_u32, 5].map(|x| {
        let area = [x as f32, 0.0, 1.0, 1.0];
        let mut glyph = rect_instance([1.0; 4], area, drawing.glyphs.data());
        glyph.block = blocks as u32 - 1 + x % 2;
        glyph
    });
    let mut encoded = Encoded {
        size: (6, 1),
        batches: vec![
            Batch::Quads {
                range: 0..4,
                image: None,
            },
            Batch::Glyphs(0..2),
        ],
        quads,
        glyphs: glyphs.into(),
        clips: vec![ClipRecord::new(NO_CLIP, 0); clips + 1],
        transforms: vec![moved; transforms + 1],
        blocks: vec![block; blocks + 1],
        ..Encoded::default()
    };
    let mut gpu = DocumentGpu::new(&drawing.device, (6, 1).into());
    let logged = warnings(|| {
        for _ in 0..2 {
            encoded.mark_all();
            drawing.draw_into(&mut gpu, &mut encoded);
        }
    });
    assert_eq!(logged, 1);
    drawing
        .read(gpu.view().texture())
        .assert_all(|x, _| if x % 2 == 0 { WHITE } else { CLEAR });
    drawing.finish();
}

#[test]
fn glyphs_past_the_largest_texture_are_left_out_with_one_warning() {
    use crate::render::text::{BlockRecord, emit::rect_instance};
    use glam::{Mat2, Vec2};
    let Some(mut drawing) = Drawing::with_limit(Some(1024)) else {
        return;
    };
    let words = 1024 * 1024 * 4;
    let data = drawing.glyphs.data_mut();
    let square = data.words()[data.unit_square() as usize..data.tofu() as usize].to_vec();
    let mut offsets = Vec::new();
    while data.words().len() <= words {
        offsets.push(data.push(&square).unwrap());
    }
    // The last record that fits, the one that crosses the end, and one after
    // it.
    let fits = offsets.len() - usize::from(data.words().len() > words) - 1;
    let after = data.push(&square).unwrap();
    let shown = [offsets[0], offsets[fits], offsets[fits + 1], after];
    let glyphs = (0..).zip(shown).map(|(x, offset): (u16, u32)| {
        let area = [f32::from(x), 0.0, 1.0, 1.0];
        let mut glyph = rect_instance([1.0; 4], area, drawing.glyphs.data());
        glyph.glyph = offset;
        glyph
    });
    let mut encoded = Encoded {
        size: (4, 1),
        batches: vec![Batch::Glyphs(0..4)],
        glyphs: glyphs.collect(),
        blocks: vec![BlockRecord::screen(
            Vec2::new(4.0, 1.0),
            Vec2::ZERO,
            Mat2::IDENTITY,
        )],
        ..Encoded::default()
    };
    let logged = warnings(|| {
        for _ in 0..2 {
            let texture = drawing.draw_encoded(&mut encoded);
            drawing
                .read(&texture)
                .assert_all(|x, _| if x < 2 { WHITE } else { CLEAR });
            drawing.glyphs.data_mut().push(&square).unwrap();
        }
    });
    assert_eq!(logged, 1);
    drawing.finish();
}

#[test]
fn instances_past_the_buffer_limit_are_skipped_with_one_warning() {
    let Some(mut drawing) = Drawing::with_device(
        |limits| limits.max_buffer_size = 65536,
        wgpu::Features::empty(),
    ) else {
        return;
    };
    let count = drawing.device.limits().max_buffer_size as usize / size_of::<QuadInstance>();
    let quad = drawing.white_quad([0., 0., 1., 1.]);
    let mut quads = vec![quad; count];
    quads.push(drawing.white_quad([1., 0., 2., 1.]));
    let mut encoded = Encoded {
        size: (2, 1),
        batches: vec![Batch::Quads {
            range: 0..quads.len() as u32,
            image: None,
        }],
        quads,
        ..Default::default()
    };
    let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
    let logged = warnings(|| {
        for _ in 0..2 {
            encoded.mark_all();
            drawing.draw_into(&mut gpu, &mut encoded);
        }
    });
    assert_eq!(logged, 1);
    let image = drawing.read(gpu.view().texture());
    assert_eq!(image.at(0, 0), [255; 4]);
    assert_eq!(image.at(1, 0), CLEAR);
}

#[test]
fn a_document_wider_than_the_largest_texture_draws_the_part_that_fits_with_one_warning() {
    let Some(mut drawing) = Drawing::with_limit(Some(1024)) else {
        return;
    };
    let document = painted_in(
        "body { margin: 0; font: 10px Ahem; color: red } div { position: absolute; top: 0; \
         left: 1000px; width: 1000px; height: 10px; background: blue } #g { opacity: 0.5; left: 0; top: 10px; \
         width: 1500px } #g::before { content: \"x\" }",
        "x<div></div><div id=g></div>",
        (1500.0, 20.0),
        1.0,
    );
    let mut encoded = drawing.encode(&document);
    assert!(!encoded.surfaces.is_empty());
    let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
    let logged = warnings(|| {
        for _ in 0..2 {
            encoded.mark_all();
            drawing.draw_into(&mut gpu, &mut encoded);
        }
    });
    assert_eq!(logged, 1);
    let image = drawing.read(gpu.view().texture());
    assert_eq!((image.width, image.height), (1024, 20));
    image.assert_all(|x, y| match (x, y) {
        (0..10, 0..10) => [255, 0, 0, 255],
        (1000.., 0..10) => [0, 0, 255, 255],
        (_, 0..10) => CLEAR,
        (0..10, _) => image.at(5, 15),
        _ => image.at(50, 15),
    });
    assert!(near(image.at(5, 15), [128, 0, 0, 128], 1));
    assert!(near(image.at(50, 15), [0, 0, 128, 128], 1));
    drawing.finish();
}
