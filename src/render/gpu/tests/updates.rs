//! Documents that change after they were uploaded.

use super::*;

#[test]
fn a_document_drawn_after_patched_encodings_equals_its_whole_encoding_drawn() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut fonts = crate::test_support::TestFonts::ahem();
    let mut document = painted_in(
        "body { margin: 0; font: 10px Ahem; color: rgb(20, 60, 20) } p { margin: 0; height: 12px }          span { background: linear-gradient(90deg, red, blue); border: 1px solid rgb(0, 90, 200) }          #t { transform: rotate(10deg); overflow: hidden; border-radius: 4px; height: 24px }          div { background: radial-gradient(lime, transparent) } u { color: rgb(200, 0, 90) }",
        "<p><span>ab</span> cd</p><div id=\"t\"><p>x <u>yy</u></p></div><p><span>e</span></p>",
        (64.0, 64.0),
        1.0,
    );
    let mut encoded = drawing.encode(&document);
    let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
    drawing.draw_into(&mut gpu, &mut encoded);
    let text = |document: &Document, nth: usize| {
        let dom = document.dom();
        dom.descendants(dom.root())
            .filter(|&node| dom.text(node).is_some())
            .nth(nth)
            .unwrap()
    };
    let mut count = 0;
    for (nth, content) in [(0, "a b c"), (3, "yyy y"), (0, "a"), (4, "f g"), (2, "")] {
        let node = text(&document, nth);
        document.dom_mut().set_text(node, content).unwrap();
        document.update(&mut fonts.env());
        let patched = crate::render::encode::patch(
            &mut encoded,
            &document,
            &mut drawing.glyphs,
            true,
            &|_| None,
        );
        // The plugin does the same if it cannot patch.
        if patched {
            count += 1;
        } else {
            encoded = drawing.encode(&document);
        }
        drawing.draw_into(&mut gpu, &mut encoded);
        let fresh = drawing.encode(&document);
        assert_eq!(drawing.read(gpu.view().texture()), drawing.draw(&fresh));
    }
    assert!(count >= 3, "only {count} encodings were patched");
    encoded.mark_all();
    let whole = drawing.encode(&document);
    assert_eq!(encoded, whole);
    let (patched, whole) = (drawing.draw(&encoded), drawing.draw(&whole));
    assert!(patched.texels.iter().any(|&byte| byte != 0));
    assert_eq!(patched, whole);
    drawing.finish();
}

#[test]
fn a_document_drawn_after_animation_frames_patched_into_its_encoding_equals_its_whole_encoding_drawn()
 {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut fonts = crate::test_support::TestFonts::ahem();
    // A picture that fades, items that fade one by one, and a box that turns.
    let css = "body { margin: 0; font: 10px Ahem; color: rgb(20, 60, 20) } \
               @keyframes dim { from { opacity: 0.2 } to { opacity: 0.9 } } \
               p { margin: 0; height: 12px; background: rgb(200, 30, 30); animation: dim 1s linear } \
               #f { margin: 4px; width: 20px; height: 10px; background: blue; animation: dim 700ms infinite }";
    for (body, moves) in [
        ("<p>ab <u>c</u></p><div id=\"f\"></div>", false),
        ("<div id=\"f\"></div><div id=\"f\" class=\"t\"></div>", true),
    ] {
        let css = format!(
            "{css} @keyframes turn {{ from {{ transform: rotate(5deg) }} to {{ transform: rotate(50deg) }} }} \
             #f.t {{ animation: turn 1s, dim 700ms infinite }}"
        );
        let mut document = painted_in(&css, body, (64.0, 64.0), 1.0);
        let mut encoded = drawing.encode(&document);
        let mut count = 0;
        for ms in [40, 90, 300, 650, 800] {
            let at = std::time::Duration::from_millis(ms);
            document.set_clock(crate::Clock {
                scene: at,
                real: at,
            });
            document.update(&mut fonts.env());
            let change = document.display_list().change.clone().unwrap();
            assert!(change.opacities, "{body} at {ms} ms");
            assert_eq!(change.transforms, moves, "{body} at {ms} ms");
            let patched = crate::render::encode::patch(
                &mut encoded,
                &document,
                &mut drawing.glyphs,
                true,
                &|_| None,
            );
            if patched {
                count += 1;
            } else {
                encoded = drawing.encode(&document);
            }
        }
        assert_eq!(count, 5, "{body}");
        let whole = drawing.encode(&document);
        assert_eq!(encoded, whole);
        let (patched, whole) = (drawing.draw(&encoded), drawing.draw(&whole));
        assert!(patched.texels.iter().any(|&byte| byte != 0));
        assert_eq!(patched, whole);
    }
    drawing.finish();
}

#[test]
fn animation_frames_uploaded_as_ranges_show_what_a_new_upload_of_each_shows() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut fonts = crate::test_support::TestFonts::ahem();
    // A picture that fades, boxes that fade on their own, turned text, and a
    // turned clip.
    let css = "body { margin: 0; font: 10px Ahem; color: rgb(20, 60, 20) } \
               @keyframes dim { from { opacity: 0.2 } to { opacity: 0.9 } } \
               @keyframes turn { from { transform: rotate(5deg) } to { transform: rotate(50deg) } } \
               p { margin: 0; height: 12px; background: rgb(200, 30, 30); animation: dim 1s linear } \
               div { margin: 4px; width: 20px; height: 12px; background: blue; animation: turn 1s, dim 700ms infinite } \
               section { width: 24px; height: 12px; overflow: hidden; border-radius: 4px; animation: turn 1s } \
               u { background: linear-gradient(lime, red) }";
    for body in [
        "<p>ab <u>c</u></p>",
        "<div></div><section>xx <u>y</u></section><div></div>",
    ] {
        let mut document = painted_in(css, body, (64.0, 64.0), 1.0);
        let mut encoded = drawing.encode(&document);
        let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
        drawing.draw_into(&mut gpu, &mut encoded);
        let whole = gpu.bytes;
        let mut last = drawing.read(gpu.view().texture());
        for ms in [40, 90, 300, 650, 800] {
            let at = std::time::Duration::from_millis(ms);
            document.set_clock(crate::Clock {
                scene: at,
                real: at,
            });
            document.update(&mut fonts.env());
            let glyphs = &mut drawing.glyphs;
            assert!(crate::render::encode::patch(
                &mut encoded,
                &document,
                glyphs,
                true,
                &|_| None
            ));
            drawing.draw_into(&mut gpu, &mut encoded);
            assert!(0 < gpu.bytes && gpu.bytes < whole, "{} {whole}", gpu.bytes);
            let shown = drawing.read(gpu.view().texture());
            assert!(shown != last, "{body} at {ms} ms");
            let fresh = drawing.encode(&document);
            assert!(shown == drawing.draw(&fresh), "{body} at {ms} ms");
            last = shown;
        }
    }
    drawing.finish();
}

#[test]
fn unchanged_upload_writes_nothing_and_a_text_edit_only_writes_the_changed_glyph() {
    use crate::render::encode::patch;
    use crate::{render::text::GlyphInstance, test_support::LayOut};
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut doc = painted_in(
        "body {margin:0;font:10px Ahem} div{background:red;height:12px}",
        "<div>unchanged</div><div>xx</div><div>untouched</div>",
        (160., 48.),
        1.,
    );
    let mut encoded = drawing.encode(&doc);
    let mut gpu = DocumentGpu::new(&drawing.device, encoded.size.into());
    gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
    assert!(gpu.bytes > encoded.glyphs.len() * size_of::<GlyphInstance>());
    gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
    assert_eq!(gpu.bytes, 0);
    let old = encoded.glyphs.clone();
    let dom = doc.dom();
    let node = dom
        .descendants(dom.root())
        .find(|&node| dom.text(node) == Some("xx"))
        .unwrap();
    doc.dom_mut().set_text(node, "xy").unwrap();
    doc.paint();
    assert!(patch(
        &mut encoded,
        &doc,
        &mut drawing.glyphs,
        true,
        &|_| None
    ));
    assert_eq!(old.len(), encoded.glyphs.len());
    assert_eq!(
        old.iter()
            .zip(&encoded.glyphs)
            .filter(|(a, b)| a != b)
            .count(),
        1
    );
    gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
    assert_eq!(gpu.bytes, size_of::<GlyphInstance>());
    gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
    assert_eq!(gpu.bytes, 0);
}

#[test]
fn adjacent_changes_on_one_texture_row_write_that_row_once() {
    let Some(drawing) = Drawing::new() else {
        return;
    };
    let mut gpu = DocumentGpu::new(&drawing.device, (1, 1).into());
    let mut encoded = Encoded {
        data: vec![0; 4096],
        size: (1, 1),
        ..Default::default()
    };
    gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
    assert_eq!(gpu.bytes, 16384);
    encoded.data[1160] = 1;
    encoded.data[1180] = 2;
    encoded.changes.data.0 = vec![1160..1161, 1180..1181];
    gpu.upload(&drawing.device, &drawing.queue, &mut encoded);
    assert_eq!(gpu.bytes, 4096);
}

#[test]
fn lines_patched_into_a_document_grow_its_buffers_and_tables_and_keep_what_was_there() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let texture = drawing.draw_patched();
    crate::render::testing::check_patched(&drawing.read(&texture).texels).unwrap();
    drawing.finish();
}
