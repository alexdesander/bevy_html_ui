//! Patched encodings while the debug highlight and the document change.

use super::*;

#[test]
fn debug_highlight_over_a_picture_patches_like_a_whole_encoding() {
    for opacity in ["0.5", "1"] {
        let mut document = painted(
            &format!(
                "body {{ font: 10px Ahem; opacity: {opacity} }} #a {{ padding: 3px; border: 2px solid }}"
            ),
            "<div id=a>one</div><div id=b>two</div>",
            1.5,
        );
        let mut glyphs = GlyphCache::default();
        let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
        assert_eq!(!encoded.passes.is_empty(), opacity == "0.5");
        for id in [Some("a"), Some("b"), None] {
            let target = id.map(|id| (document.dom().element_by_id(id).unwrap(), None));
            document.set_debug_highlight(target);
            document.paint();
            assert!(patch(&mut encoded, &document, &mut glyphs, true, &|_| None));
            let whole = encode(&document, &mut glyphs, true, &|_| None);
            assert_eq!(encoded, whole, "{}", differences(&encoded, &whole));
        }
    }
}

#[test]
fn debug_highlight_changes_with_scrolls_and_repaints_patch_or_encode_like_a_whole_encoding() {
    for opacity in ["0.5", "1"] {
        let mut document = painted(
            &format!(
                "body {{ font: 10px Ahem }} #p {{ opacity: {opacity} }} \
                 section {{ height: 30px; overflow: auto }} div {{ padding: 2px; margin: 1px }} \
                 #c::before {{ content: 'x'; border: 1px solid }} #c {{ background: blue }} #c.red {{ background: red }} \
                 #p.fade {{ opacity: 0.25 }}"
            ),
            "<div id=p>pic</div><section id=s><div id=a>one</div><div id=b>two</div><div style='height: 90px'></div></section><div id=c>c</div>",
            1.5,
        );
        let [s, a, b, c, p] =
            ["s", "a", "b", "c", "p"].map(|id| document.dom().element_by_id(id).unwrap());
        let mut glyphs = GlyphCache::default();
        let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
        let before = Some(crate::PseudoElement::Before);
        // Each step, and whether only the highlight changed.
        type Step<'a> = (&'a dyn Fn(&mut Document), bool);
        let steps: [Step; 8] = [
            (&|d| d.set_debug_highlight(Some((a, None))), true),
            (&|d| d.scroll_to(s, 0., 12.), false),
            (
                &|d| {
                    d.scroll_to(s, 0., 4.);
                    d.set_debug_highlight(Some((b, None)));
                },
                false,
            ),
            (
                &|d| {
                    d.dom_mut().add_class(c, "red").unwrap();
                    d.set_debug_highlight(Some((c, before)));
                },
                false,
            ),
            (&|d| d.set_debug_highlight(Some((c, None))), true),
            (
                &|d| {
                    d.dom_mut().add_class(p, "fade").unwrap();
                    d.set_debug_highlight(Some((p, None)));
                },
                false,
            ),
            (&|d| d.dom_mut().remove_class(p, "fade").unwrap(), false),
            (&|d| d.set_debug_highlight(None), true),
        ];
        for (step, (change, alone)) in steps.iter().enumerate() {
            change(&mut document);
            document.paint();
            let patched = patch(&mut encoded, &document, &mut glyphs, true, &|_| None);
            if *alone {
                assert!(patched, "{opacity} step {step}");
            }
            if !patched {
                encoded = encode(&document, &mut glyphs, true, &|_| None);
            }
            let whole = encode(&document, &mut glyphs, true, &|_| None);
            assert_eq!(
                encoded,
                whole,
                "{opacity} step {step}: {}",
                differences(&encoded, &whole)
            );
        }
    }
}

#[test]
fn debug_highlight_in_and_under_opening_pickers_patches_like_a_whole_encoding() {
    let mut fonts = crate::test_support::TestFonts::ahem();
    let css = "body { margin: 0; font: 10px Ahem } option { padding: 1px } \
               #b, #b::picker(select) { appearance: base-select }";
    let body = "<p>text</p><select id=a><option>one</option><option id=o selected>two</option></select>\
                <select id=b><option>three</option><option id=f>four</option></select><p>more</p>";
    let mut document = painted(css, body, 1.0);
    let mut glyphs = GlyphCache::default();
    let mut encoded = encode(&document, &mut glyphs, true, &|_| None);
    let [a, b, o, f] = ["a", "b", "o", "f"].map(|id| document.dom().element_by_id(id).unwrap());
    for (step, (select, open, target)) in [
        (b, true, b),
        (b, true, f),
        (b, false, f),
        (a, true, o),
        (a, true, a),
        (a, false, a),
    ]
    .into_iter()
    .enumerate()
    {
        document.dom_mut().set_open(select, open);
        document.set_debug_highlight(Some((target, None)));
        document.update(&mut fonts.env());
        let list = document.display_list();
        assert!(
            list.same_content(&document.whole_display_list()),
            "step {step}"
        );
        // An option of a closed picker has no box.
        assert_eq!(list.highlight == 0, step == 2, "step {step}");
        assert!(
            patch(&mut encoded, &document, &mut glyphs, true, &|_| None),
            "step {step}"
        );
        let whole = encode(&document, &mut glyphs, true, &|_| None);
        assert_eq!(
            encoded,
            whole,
            "step {step}: {}",
            differences(&encoded, &whole)
        );
    }
}
