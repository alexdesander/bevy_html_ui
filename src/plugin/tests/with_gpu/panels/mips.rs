//! The mip levels of panels, compared with an average computed on the CPU.

use super::{super::support::*, panel};
use crate::{UiDocument, plugin::render_app::UiRender, render::gpu::panel_image::Resolve};
use bevy::app::App;
use bevy_ecs::prelude::*;
use bevy_render::RenderApp;
use glam::UVec2;

/// The linear, premultiplied color of a pixel that is premultiplied in sRGB.
fn linear_panel_pixel([r, g, b, a]: [u8; 4]) -> [f64; 4] {
    if a == 0 {
        return [0.0; 4];
    }
    let alpha = f64::from(a) / 255.0;
    let channel = |byte: u8| {
        let c = f64::from(byte) / f64::from(a);
        let linear = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
        linear * alpha
    };
    [channel(r), channel(g), channel(b), alpha]
}

/// Chooses the format of the textures between the levels: with float channels, or
/// the one for devices that cannot draw into those.
fn use_scratch_format(app: &mut App, float: bool) {
    let device = render(app).gpu.device.clone();
    app.sub_app_mut(RenderApp)
        .world_mut()
        .resource_mut::<UiRender>()
        .resolve = Resolve::new(&device, float);
}

/// Compares every level of a panel with the average of the document's pixels under
/// each texel. The pixels at the edge of that area count by the part inside.
fn check_panel_mips(app: &App, entity: Entity) {
    let image = drawn(app, entity);
    let panel = panel(app, entity);
    assert_eq!(panel.format(), wgpu::TextureFormat::Rgba8UnormSrgb);
    let (mut w, mut h) = (image.width as usize, image.height as usize);
    assert_eq!(panel.mip_level_count(), w.max(h).ilog2() + 1);
    let mut pixels: Vec<_> = image
        .texels
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(linear_panel_pixel)
        .collect();
    for level in 0..panel.mip_level_count() {
        let bytes = read_level(app, panel, level).texels;
        assert_eq!(bytes.len(), w * h * 4);
        for (i, &value) in pixels.iter().flatten().enumerate() {
            let encoded = if i % 4 == 3 {
                value
            } else if value <= 0.0031308 {
                12.92 * value
            } else {
                1.055 * value.powf(1.0 / 2.4) - 0.055
            };
            let expected = (encoded * 255.0).round() as u8;
            let tolerance = if level == 0 { 1 } else { 2 };
            assert!(
                bytes[i].abs_diff(expected) <= tolerance,
                "{w}x{h} level {level} byte {i}: got {}, expected {expected}",
                bytes[i]
            );
        }
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let dx = w as f64 / nw as f64;
        let dy = h as f64 / nh as f64;
        let mut next = vec![[0.0; 4]; nw * nh];
        for (i, pixel) in next.iter_mut().enumerate() {
            let (left, top) = ((i % nw) as f64 * dx, (i / nw) as f64 * dy);
            let (right, bottom) = (left + dx, top + dy);
            for y in top as usize..h.min(bottom.ceil() as usize) {
                for x in left as usize..w.min(right.ceil() as usize) {
                    let width = right.min((x + 1) as f64) - left.max(x as f64);
                    let height = bottom.min((y + 1) as f64) - top.max(y as f64);
                    for (sum, value) in pixel.iter_mut().zip(pixels[y * w + x]) {
                        *sum += value * width * height / (dx * dy);
                    }
                }
            }
        }
        pixels = next;
        (w, h) = (nw, nh);
    }
}

#[test]
fn panel_mips_average_linear_premultiplied_color_over_even_and_odd_footprints() {
    let folder = Folder::new("panel-mips");
    folder.write("page.css", "body { margin: 0 } div { position: absolute; top: 2px; left: 3px; right: 0; bottom: 0; border-right: 1px solid red; border-bottom: 1px solid lime; background: linear-gradient(40deg, #15287460, #eb7391dd) }");
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    for float in [true, false] {
        use_scratch_format(&mut app, float);
        let even = app
            .world_mut()
            .spawn(UiDocument::panel(source.clone(), UVec2::new(64, 48)))
            .id();
        let odd = show(
            &mut app,
            UiDocument::panel(source.clone(), UVec2::new(37, 23)),
        );
        for entity in [even, odd] {
            let image = drawn(&app, entity);
            assert_eq!(image.at(0, 0), CLEAR);
            assert!(matches!(image.at(9, 10)[3], 1..=254));
            assert_eq!(image.at(image.width - 1, 10), RED);
            check_panel_mips(&app, entity);
            app.world_mut().despawn(entity);
        }
    }
}

#[test]
fn panels_of_one_size_share_scratch_targets_and_thin_panels_keep_every_texel() {
    let folder = Folder::new("panel-thin");
    let css = |gradient: &str| {
        format!(
            "body {{ margin: 0 }} div {{ position: absolute; inset: 0; \
             background: linear-gradient({gradient}) }}"
        )
    };
    folder.write("a.css", css("70deg, #15287460, #eb7391dd 40%, lime"));
    folder.write("b.css", css("200deg, #f0a000, #0000ff30, #ffffff"));

    folder.write("a.html", page_with(&["a.css"], "<div></div>"));
    folder.write("b.html", page_with(&["b.css"], "<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let (a, b) = (load(&mut app, "a.html"), load(&mut app, "b.html"));
    // A side of 3 texels shrinks to 1 while the other side stays 1.
    let panels = [
        (a.clone(), UVec2::new(13, 3)),
        (b.clone(), UVec2::new(13, 3)),
        (a, UVec2::new(1, 9)),
        (b, UVec2::new(3, 1)),
    ];
    let entities: Vec<_> = panels
        .into_iter()
        .map(|(source, size)| app.world_mut().spawn(UiDocument::panel(source, size)).id())
        .collect();
    run(&mut app);
    assert_eq!(passes(&app), (4, 0));
    assert!(drawn(&app, entities[0]).texels != drawn(&app, entities[1]).texels);
    for &entity in &entities {
        check_panel_mips(&app, entity);
    }
}

#[test]
fn panels_of_one_and_two_texels_resolve_every_level_from_the_document() {
    let folder = Folder::new("panel-tiny");
    folder.write(
        "page.css",
        "body { margin: 0 } div { position: absolute; inset: 0; \
         background: linear-gradient(70deg, #15287460, #eb7391dd 40%, lime) }",
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    // Level 1, where there is one, is the last and comes from the document alone.
    let sizes = [(1, 1), (2, 2), (2, 1), (1, 2), (3, 2)];
    let entities: Vec<_> = sizes
        .into_iter()
        .map(|(w, h)| {
            let document = UiDocument::panel(source.clone(), UVec2::new(w, h));
            app.world_mut().spawn(document).id()
        })
        .collect();
    run(&mut app);
    assert_eq!(passes(&app), (5, 0));
    assert_eq!(panel(&app, entities[0]).mip_level_count(), 1);
    let two = drawn(&app, entities[1]);
    assert!(
        two.texels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|t| matches!(t[3], 1..=254))
    );
    assert!(two.at(0, 0) != two.at(1, 1));
    for &entity in &entities {
        check_panel_mips(&app, entity);
    }
}

#[test]
fn a_panel_odd_on_both_sides_at_every_level_keeps_fine_detail_in_its_mips() {
    let folder = Folder::new("panel-deep");
    // Stripes of one texel show errors of the area, and the dark opaque band shows
    // errors of the precision.
    folder.write(
        "page.css",
        "body { margin: 0 } div { position: absolute; inset: 0; background: \
         linear-gradient(90deg, #ff000080 1px, transparent 1px) 0 0 / 3px 100%, \
         linear-gradient(#0a140c30 1px, transparent 1px) 0 0 / 100% 3px, \
         linear-gradient(20deg, #0a0a0a 30%, #0204080c, #eb7391dd 70%, #10ff2040) }",
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    // 255 and 127 halve to odd sizes down to 1, so every level splits texels.
    for float in [true, false] {
        use_scratch_format(&mut app, float);
        let entity = show(
            &mut app,
            UiDocument::panel(source.clone(), UVec2::new(255, 127)),
        );
        assert_eq!(panel(&app, entity).mip_level_count(), 8);
        let image = drawn(&app, entity);
        let (stripe, gap) = (image.at(0, image.height - 2), image.at(1, image.height - 2));
        assert!(
            stripe[0] > gap[0] && gap[3] == 255 && gap[..3] != [0; 3],
            "{stripe:?} {gap:?}"
        );
        check_panel_mips(&app, entity);
        app.world_mut().despawn(entity);
    }
}
