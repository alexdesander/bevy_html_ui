//! Changes of pseudo-elements and of the text that they generate.

use super::*;
use crate::limits::MAX_GENERATED_TEXT;

/// An updated document of 100 paragraphs with the pseudo-elements of `css`,
/// with its fonts, its sheets and the paragraphs.
fn paragraphs(css: &str) -> (Document, TestFonts, Vec<SheetEntry>, Vec<NodeId>) {
    let css = format!("body {{ margin: 0; font: 10px/1 Ahem }} {css}");
    let (document, fonts, sheets) = updated(&css, &"<p>a<b>b</b></p>".repeat(100));
    let dom = document.dom();
    let paragraphs = dom.children(dom.body().unwrap()).collect();
    (document, fonts, sheets, paragraphs)
}

#[test]
fn a_change_of_a_pseudo_element_redoes_only_what_it_changes() {
    let css = "p::before { content: \"x\" } .text::before { content: \"yy\" } \
               .color::before { color: red } .off::before { content: none } \
               .empty::before { content: \"\" } .block::before { display: block } \
               .grad::before { background: linear-gradient(red, blue) } \
               .after::after { content: \"z\"; display: inline-block }";
    // The boxes that are built, the texts that are shaped, and whether anything
    // is laid out.
    for (class, boxed, shaped, laid_out) in [
        ("color", 0, 0, false),
        ("grad", 0, 0, false),
        ("text", 0, 1, true),
        ("off", 0, 1, true),
        ("empty", 0, 1, true),
        ("block", 2, 2, true),
        ("after", 2, 2, true),
        ("none", 0, 0, false),
    ] {
        let (mut document, mut fonts, sheets, paragraphs) = paragraphs(css);
        for on in [true, false] {
            document
                .dom_mut()
                .toggle_class(paragraphs[50], class, on)
                .unwrap();
            let (work, _) = update(&mut document, &mut fonts);
            compare(&document, &sheets, &mut fonts)
                .unwrap_or_else(|error| panic!("{class} {on}: {error}"));
            assert!(work.styled <= 4, "{class} {on}: {work:?}");
            assert_eq!(work.laid_out > 0, laid_out, "{class} {on}: {work:?}");
            assert!(work.laid_out < 10, "{class} {on}: {work:?}");
            if on {
                assert_eq!((work.boxed, work.shaped), (boxed, shaped), "{class}");
            }
        }
    }
}

#[test]
fn an_element_without_matching_pseudo_element_rules_has_no_style_for_one() {
    let (document, _, _, paragraphs) = paragraphs(
        "p.x::before { content: \"a\" } p::after { color: red } b::before { content: normal }",
    );
    for &p in &paragraphs {
        for pseudo in PseudoElement::ALL {
            assert!(document.pseudo_style(p, pseudo).is_none());
        }
    }
    assert_eq!(document.work().boxed, 102);
    let (plain, _, _, _) = self::paragraphs("");
    assert_eq!(document.work().boxed, plain.work().boxed);
}

#[test]
fn generated_text_past_its_limit_is_left_out_from_its_place_on_with_one_diagnostic() {
    let text = "x ".repeat(MAX_GENERATED_TEXT / 64);
    let css = format!(
        "p.big::before {{ content: \"{text}\"; display: none }} p::after {{ content: \"z\" }}"
    );
    let (mut document, mut fonts, sheets, paragraphs) = paragraphs(&css);
    for &p in &paragraphs[..40] {
        document.dom_mut().add_class(p, "big").unwrap();
    }
    let said = |diagnostics: &[crate::StyleDiagnostic]| -> usize {
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.diagnostic.message.contains("generate more than"))
            .count()
    };
    assert_eq!(said(&document.update(&mut fonts.env())), 1);
    let kept = |document: &Document, pseudo| -> Vec<usize> {
        (0..paragraphs.len())
            .filter(|&index| {
                let style = document.pseudo_style(paragraphs[index], pseudo);
                style.is_some_and(|style| style.generated_text().is_some())
            })
            .collect()
    };
    // 31 long texts fit, with the short texts of as many paragraphs.
    let first: Vec<usize> = (0..31).collect();
    assert_eq!(kept(&document, PseudoElement::Before), first);
    assert_eq!(kept(&document, PseudoElement::After), first);
    compare(&document, &sheets, &mut fonts).unwrap();
    // What was left out comes back once there is room for it.
    for &p in &paragraphs[..20] {
        document.dom_mut().remove_class(p, "big").unwrap();
    }
    assert_eq!(said(&document.update(&mut fonts.env())), 0);
    assert_eq!(kept(&document, PseudoElement::Before).len(), 20);
    assert_eq!(kept(&document, PseudoElement::After).len(), 100);
    compare(&document, &sheets, &mut fonts).unwrap();
}
