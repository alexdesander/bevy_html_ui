//! Encodings that are patched along many updates, each compared with a whole
//! encoding.

use super::*;
use crate::test_support::Random;

/// Updates a document at random, once for each of the `seeds`. After each
/// update, a patched encoding has to equal a whole one. Returns how many
/// updates were patched.
fn patched_sequences(seeds: std::ops::Range<u64>) -> usize {
    let mut patched = 0;
    for seed in seeds {
        let mut glyphs = GlyphCache::default();
        let mut kept: Option<Encoded> = None;
        let result = crate::document::update_tests::random_updates(seed, 12, |document| {
            let whole = encode(document, &mut glyphs, true, &any_image);
            let encoded = kept.get_or_insert_with(|| whole.clone());
            encoded.clear_changes();
            let before = encoded.clone();
            if patch(encoded, document, &mut glyphs, true, &any_image) {
                patched += 1;
                check_uploads(&before, encoded);
                encoded.mark_all();
            } else {
                *encoded = encode(document, &mut glyphs, true, &any_image);
            }
            if *encoded != whole {
                return Err(differences(encoded, &whole));
            }
            Ok(())
        });
        if let Err(error) = result {
            panic!("{error}");
        }
    }
    patched
}

#[test]
fn an_encoding_patched_along_random_change_sequences_equals_a_whole_encoding() {
    let patched = patched_sequences(0..300);
    assert!(patched > 500, "only {patched} updates were patched");
}

#[test]
fn an_encoding_patched_along_random_scrolls_equals_a_whole_encoding() {
    let mut patched = 0;
    for seed in 0..60 {
        let mut glyphs = GlyphCache::default();
        let mut kept: Option<Encoded> = None;
        crate::document::update_tests::scroll_sequence(seed, |document, work| {
            let whole = encode(document, &mut glyphs, true, &any_image);
            let encoded = kept.get_or_insert_with(|| whole.clone());
            if patch(
                &mut encoded.clone(),
                document,
                &mut glyphs,
                false,
                &any_image,
            ) {
                return Err(String::from("an update was patched with other hinting"));
            }
            if patch(encoded, document, &mut glyphs, true, &any_image) {
                patched += usize::from(work.scrolled > 0);
            } else {
                *encoded = encode(document, &mut glyphs, true, &any_image);
            }
            if *encoded != whole {
                return Err(differences(encoded, &whole));
            }
            Ok(())
        })
        .unwrap();
    }
    assert!(patched > 100, "only {patched} scrolls were patched");
}

#[test]
fn an_encoding_patched_along_random_animation_frames_equals_a_whole_encoding() {
    // How many patched updates moved transforms, faded pictures and faded
    // items.
    let mut patched = [0; 3];
    for seed in 0..80 {
        let mut glyphs = GlyphCache::default();
        let mut kept: Option<Encoded> = None;
        crate::document::update_tests::motion_sequence(seed, |document| {
            let whole = encode(document, &mut glyphs, true, &any_image);
            let encoded = kept.get_or_insert_with(|| whole.clone());
            let change = document.display_list().change.clone();
            let before = encoded.clone();
            if patch(encoded, document, &mut glyphs, true, &any_image) {
                if let Some(change) = change.filter(|change| change.from == before.revision) {
                    patched[0] += usize::from(change.transforms);
                    let faded = |kind: bool| {
                        usize::from(change.opacities && before.passes.is_empty() != kind)
                    };
                    patched[1] += faded(false);
                    patched[2] += faded(true);
                }
            } else {
                *encoded = encode(document, &mut glyphs, true, &any_image);
            }
            if *encoded != whole {
                return Err(differences(encoded, &whole));
            }
            Ok(())
        })
        .unwrap();
    }
    assert!(
        patched.iter().all(|&count| count > 50),
        "patched {patched:?}"
    );
}

#[test]
fn an_encoding_patched_along_random_class_style_size_and_text_changes_equals_a_whole_encoding() {
    let mut patched = [0; 4];
    for seed in 0..200 {
        let mut glyphs = GlyphCache::default();
        let mut kept: Option<Encoded> = None;
        let result = crate::document::update_tests::style_updates(seed, 10, |document, kind| {
            let whole = encode(document, &mut glyphs, true, &any_image);
            let encoded = kept.get_or_insert_with(|| whole.clone());
            if patch(encoded, document, &mut glyphs, true, &any_image) {
                patched[kind as usize] += 1;
            } else {
                *encoded = encode(document, &mut glyphs, true, &any_image);
            }
            if *encoded != whole {
                return Err(differences(encoded, &whole));
            }
            Ok(())
        });
        if let Err(error) = result {
            panic!("{error}");
        }
    }
    let least = [("class", 100), ("style", 100), ("size", 150), ("text", 80)];
    for ((kind, least), count) in least.into_iter().zip(patched) {
        assert!(
            count >= least,
            "only {count} {kind} updates were patched: {patched:?}"
        );
    }
}

#[test]
fn an_encoding_patched_along_text_changes_beside_groups_transforms_and_clips_equals_a_whole_encoding()
 {
    let css = "body { margin: 0; font: 10px Ahem } p { margin: 0; height: 12px; width: 70px } \
               .f { opacity: 0.5; height: 4px; background: rgb(0, 200, 0) } .g { opacity: 0.25 } \
               .t { transform: rotate(7deg) translate(2px, 1px); height: 26px } .w { transform: translate(3px, 2px); height: 13px } \
               .c { overflow: hidden; border-radius: 3px; height: 20px } .s { box-shadow: 1px 1px 2px blue } \
               span { background: linear-gradient(red, blue); border: 1px solid } u { color: rgb(200, 0, 90) }";
    let parts = [
        "<div class=\"f\"></div>",
        "<div class=\"g\"><div class=\"f\"></div></div>",
        "<div class=\"t\"><p>t <span>u</span></p></div>",
        "<div class=\"w\"><p>w</p></div>",
        "<div class=\"c\"><p class=\"s\">c <u>d</u></p></div>",
        "<p><span>s</span> e</p>",
        "<p>p</p>",
    ];
    let texts = ["", "a", "bb b", "c c c c c c c c c c c c c c", "dd", "e e"];
    let (mut patched, mut beside_groups, mut transformed) = (0, 0, 0);
    for seed in 0..100 {
        let mut random = crate::test_support::Random::new(seed);
        let body: String = std::iter::once("<p>q</p>")
            .chain((0..3 + random.below(8)).map(|_| parts[random.below(parts.len())]))
            .collect();
        let mut fonts = crate::test_support::TestFonts::ahem();
        let mut document = painted(css, &body, 1.0);
        let mut glyphs = GlyphCache::default();
        let mut encoded = encode(&document, &mut glyphs, true, &any_image);
        for _ in 0..10 {
            for _ in 0..1 + random.below(2) {
                let dom = document.dom();
                let nodes: Vec<_> = dom
                    .descendants(dom.root())
                    .filter(|&node| dom.text(node).is_some())
                    .collect();
                let node = nodes[random.below(nodes.len())];
                document
                    .dom_mut()
                    .set_text(node, random.pick(&texts))
                    .unwrap();
            }
            document.update(&mut fonts.env());
            let list = document.display_list();
            if patch(&mut encoded, &document, &mut glyphs, true, &any_image) {
                patched += 1;
                beside_groups += usize::from(
                    list.items
                        .iter()
                        .any(|item| matches!(item, Item::BeginGroup { .. })),
                );
                transformed += usize::from(!list.transforms.is_empty());
            } else {
                encoded = encode(&document, &mut glyphs, true, &any_image);
            }
            let whole = encode(&document, &mut glyphs, true, &any_image);
            assert_eq!(
                encoded,
                whole,
                "seed {seed}: {}",
                differences(&encoded, &whole)
            );
        }
    }
    assert!(
        patched > 300 && beside_groups > 200 && transformed > 200,
        "patched {patched}, beside groups {beside_groups}, transformed {transformed}"
    );
}

#[test]
fn an_encoding_patched_as_pickers_open_and_close_equals_a_whole_encoding() {
    let mut fonts = crate::test_support::TestFonts::ahem();
    let css = "body { margin: 0; font: 10px Ahem } select { margin: 0 } \
               option:checked { color: red } #b, #b::picker(select) { appearance: base-select }";
    let body = "<p>text</p><select id=\"a\"><option>one</option><option selected>two</option></select>\
                <select id=\"b\"><option>three</option><option>four</option></select><p>more</p>";
    let mut document = painted(css, body, 1.0);
    let mut glyphs = GlyphCache::default();
    let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
    let [a, b] = ["a", "b"].map(|id| document.dom().element_by_id(id).unwrap());
    for (select, on) in [
        (a, true),
        (a, false),
        (b, true),
        (b, false),
        (a, true),
        (a, false),
    ] {
        document.dom_mut().set_open(select, on);
        document.update(&mut fonts.env());
        assert!(patch(&mut encoded, &document, &mut glyphs, true, &|_| None));
        let whole = encode(&document, &mut glyphs, true, &|_| None);
        assert_eq!(encoded, whole, "{}", differences(&encoded, &whole));
    }
}

#[test]
fn the_changes_of_all_updates_since_an_upload_name_all_that_differs_from_it() {
    // The encoding as it was at the last upload. There is one after every third
    // update.
    #[derive(Default)]
    struct Uploads {
        glyphs: GlyphCache,
        kept: Option<(Encoded, Encoded)>,
        updates: usize,
        patched: usize,
    }
    impl Uploads {
        fn update(&mut self, document: &Document) {
            let glyphs = &mut self.glyphs;
            let (encoded, uploaded) = self.kept.get_or_insert_with(|| {
                let encoded = encode(document, glyphs, true, &any_image);
                (encoded.clone(), encoded)
            });
            if patch(encoded, document, glyphs, true, &any_image) {
                self.patched += 1;
            } else {
                *encoded = encode(document, glyphs, true, &any_image);
            }
            self.updates += 1;
            if self.updates.is_multiple_of(3) {
                check_uploads(uploaded, encoded);
                encoded.clear_changes();
                uploaded.clone_from(encoded);
            }
        }
    }
    let mut patched = [0; 5];
    for seed in 0..20 {
        let mut uploads: [Uploads; 5] = Default::default();
        let [scrolls, motion, styles, changes, highlights] = &mut uploads;
        crate::document::update_tests::scroll_sequence(seed, |document, _| {
            scrolls.update(document);
            Ok(())
        })
        .unwrap();
        crate::document::update_tests::motion_sequence(seed, |document| {
            motion.update(document);
            Ok(())
        })
        .unwrap();
        crate::document::update_tests::style_updates(seed, 10, |document, _| {
            styles.update(document);
            Ok(())
        })
        .unwrap();
        crate::document::update_tests::random_updates(seed, 12, |document| {
            changes.update(document);
            Ok(())
        })
        .unwrap();
        let opacity = if seed % 2 == 0 { "0.5" } else { "1" };
        let css = format!("body {{ font: 10px Ahem; opacity: {opacity} }} b {{ padding: 3px }}");
        let mut document = painted(&css, "<b>a</b><b>b</b><p>c</p>", 1.0);
        let mut random = Random::new(seed);
        for _ in 0..12 {
            let dom = document.dom();
            let nodes: Vec<_> = dom.descendants(dom.body().unwrap()).collect();
            let node = nodes[random.below(nodes.len())];
            let shown = random.below(4) != 0 && dom.text(node).is_none();
            document.set_debug_highlight(shown.then_some((node, None)));
            document.paint();
            highlights.update(&document);
        }
        for (sum, uploads) in patched.iter_mut().zip(&uploads) {
            *sum += uploads.patched;
        }
    }
    assert!(patched.iter().all(|&count| count > 40), "{patched:?}");
}

#[test]
fn a_translation_that_starts_or_stops_keeping_whole_pixels_encodes_whole() {
    let mut fonts = crate::test_support::TestFonts::ahem();
    let css = "body { margin: 0; font: 10px Ahem } div { animation: s 1s linear } \
               @keyframes s { from { transform: translate(2px) } to { transform: translate(6px) } }";
    let mut document = painted(css, "<div>ab</div>", 1.0);
    let mut glyphs = GlyphCache::default();
    let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
    // The time in ms, and whether the transform keeps whole pixels before and
    // after it.
    for (ms, kept) in [(250, true), (300, false), (400, true), (500, false)] {
        let at = std::time::Duration::from_millis(ms);
        document.set_clock(crate::Clock {
            scene: at,
            real: at,
        });
        document.update(&mut fonts.env());
        let change = document.display_list().change.clone().unwrap();
        assert!(change.transforms && change.splices.is_empty(), "{ms} ms");
        let patched = patch(&mut encoded, &document, &mut glyphs, true, &|_| None);
        assert_eq!(patched, kept, "{ms} ms");
        if !patched {
            encoded = encode(&document, &mut glyphs, true, &|_| None);
        }
        let whole = encode(&document, &mut glyphs, true, &|_| None);
        assert_eq!(encoded, whole, "{ms} ms: {}", differences(&encoded, &whole));
    }
}

#[test]
fn a_caret_blink_and_a_scroll_in_one_update_are_patched_together() {
    let mut fonts = crate::test_support::TestFonts::ahem();
    let css = "body { margin: 0; font: 10px Ahem } #s { height: 50px; overflow: auto } \
               #s p { height: 200px; margin: 0 }";
    let body = "<input id=t value=abc><div id=s><p>text</p></div>";
    let mut document = painted(css, body, 1.0);
    let [field, scroller] = ["t", "s"].map(|id| document.dom().element_by_id(id).unwrap());
    assert!(document.focus(field));
    document.set_time(std::time::Duration::ZERO);
    document.update(&mut fonts.env());
    let mut glyphs = GlyphCache::default();
    let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
    let blinked = document.work().blinked;
    for step in 1..=4_u32 {
        document.set_time(std::time::Duration::from_millis(500) * step);
        document.scroll_to(scroller, 0.0, 10.0 * step as f32);
        document.update(&mut fonts.env());
        assert!(patch(&mut encoded, &document, &mut glyphs, true, &|_| None));
        let whole = encode(&document, &mut glyphs, true, &|_| None);
        assert_eq!(encoded, whole, "{}", differences(&encoded, &whole));
    }
    assert_eq!(document.work().blinked - blinked, 4);
}

#[test]
fn a_patch_that_adds_words_and_blocks_moves_those_of_the_items_after_it() {
    let mut fonts = crate::test_support::TestFonts::ahem();
    let css = "body { margin: 0; font: 10px Ahem } p { width: 50px; height: 60px; margin: 0 }                    span { background: linear-gradient(red, blue); border: 1px solid }                    div { height: 5px; background: radial-gradient(red, lime) }";
    let body = "<p><span>aa</span></p><p>b</p><div></div><p><span>c</span></p>";
    let mut document = painted(css, body, 1.0);
    let mut glyphs = GlyphCache::default();
    let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
    let dom = document.dom();
    let node = dom
        .descendants(dom.root())
        .find(|&node| dom.text(node) == Some("aa"))
        .unwrap();
    for content in ["aaa bbb ccc", "aa", "a b c d e f g", "a"] {
        let words = encoded.data.len();
        document.dom_mut().set_text(node, content).unwrap();
        document.update(&mut fonts.env());
        assert!(
            patch(&mut encoded, &document, &mut glyphs, true, &|_| None),
            "{content:?}"
        );
        let whole = encode(&document, &mut glyphs, true, &|_| None);
        assert_eq!(encoded, whole, "{}", differences(&encoded, &whole));
        assert_ne!(encoded.data.len(), words, "{content:?}");
    }
}

#[test]
fn a_patch_from_another_revision_or_with_pictures_encodes_nothing_and_says_so() {
    let mut fonts = crate::test_support::TestFonts::ahem();
    let css = "body { margin: 0; font: 10px Ahem } p { background: linear-gradient(red, blue) }";
    let mut document = painted(css, "<p>a</p><p>b</p><p>c</p>", 1.0);
    let mut glyphs = GlyphCache::default();
    let stale = encode(&document, &mut glyphs, true, &|_| None);
    let text = |document: &Document, nth: usize| {
        let dom = document.dom();
        dom.descendants(dom.root())
            .filter(|&node| dom.text(node).is_some())
            .nth(nth)
            .unwrap()
    };
    for content in ["aa a", "b"] {
        let node = text(&document, 1);
        document.dom_mut().set_text(node, content).unwrap();
        document.update(&mut fonts.env());
    }
    let mut encoded = stale.clone();
    assert!(!patch(&mut encoded, &document, &mut glyphs, true, &|_| {
        None
    }));
    // The kept encoding is one revision behind, so it can be patched.
    let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
    let node = text(&document, 0);
    document.dom_mut().set_text(node, "xyz").unwrap();
    document.update(&mut fonts.env());
    assert!(patch(&mut encoded, &document, &mut glyphs, true, &|_| None));
    assert_eq!(encoded, encode(&document, &mut glyphs, true, &|_| None));
    // With other hinting it cannot.
    let node = text(&document, 0);
    document.dom_mut().set_text(node, "x").unwrap();
    document.update(&mut fonts.env());
    assert!(!patch(
        &mut encoded.clone(),
        &document,
        &mut glyphs,
        false,
        &|_| None
    ));
    // A document with a group that is a picture cannot be patched either.
    let css = "body { margin: 0; font: 10px Ahem } div { opacity: 0.5 } span { background: red }";
    let mut document = painted(css, "<div><span>a</span> <span>b</span></div>", 1.0);
    let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
    assert!(!encoded.passes.is_empty() && encoded.spans.is_none());
    let node = text(&document, 0);
    document.dom_mut().set_text(node, "c").unwrap();
    document.update(&mut fonts.env());
    assert!(document.display_list().change.is_some());
    assert!(!patch(&mut encoded, &document, &mut glyphs, true, &|_| {
        None
    }));
}
