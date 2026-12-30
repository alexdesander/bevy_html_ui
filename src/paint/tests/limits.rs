//! What is left out past the limit of items.

use super::*;

#[test]
fn items_past_the_limit_are_left_out_with_one_diagnostic() {
    use crate::{limits::MAX_PAINT_ITEMS, test_support::TestFonts};
    let layer = format!("linear-gradient({}, blue)", vec!["red"; 39].join(", "));
    let css = format!(
        "p {{ height: 1px; background: {} }}",
        vec![format!("{layer} 0 0 / 2px 2px no-repeat"); 64].join(", ")
    );
    let weight = 64 * 41;
    for (count, cut) in [
        (MAX_PAINT_ITEMS / weight, false),
        (MAX_PAINT_ITEMS / weight + 1, true),
        (MAX_PAINT_ITEMS / weight + 9, true),
    ] {
        let viewport = Viewport {
            width: 100.0,
            height: 100.0,
            scale: 1.0,
        };
        let mut document = new_document(&css, &"<p></p>".repeat(count), viewport);
        let mut fonts = TestFonts::ahem();
        let diagnostics = document.update(&mut fonts.env());
        let items = document.display_list().items.len();
        assert_eq!(diagnostics.len(), usize::from(cut), "{diagnostics:?}");
        if cut {
            assert!(
                diagnostics[0]
                    .diagnostic
                    .message
                    .contains("paints more than"),
                "{diagnostics:?}"
            );
            assert_eq!(items, MAX_PAINT_ITEMS / 41);
        } else {
            assert_eq!(items, count * 64);
        }
        // The diagnostic comes once, not with every list.
        let html = document.dom().document_element().unwrap();
        let dom = document.dom_mut();
        dom.set_attribute(html, "style", "background: red").unwrap();
        assert_eq!(document.update(&mut fonts.env()), Vec::new());
    }
}

#[test]
fn gradients_that_paint_nothing_count_toward_the_limit_of_items() {
    use crate::{limits::MAX_PAINT_ITEMS, test_support::TestFonts};
    let layer = format!("linear-gradient({})", vec!["transparent"; 256].join(", "));
    let layers = vec![layer; 64].join(", ");
    // A border image whose areas are all empty.
    let border = format!("linear-gradient({}) 0 / 0", vec!["red"; 256].join(", "));
    for (css, weight) in [
        (format!("background: {layers}"), 64 * 256),
        (format!("border-image: {border}"), 256),
    ] {
        let css = format!("p, div {{ height: 1px }} p {{ {css} }} div {{ background: red }}");
        let most = MAX_PAINT_ITEMS / weight;
        for (count, items) in [(most - 1, 1), (most, 0)] {
            let viewport = Viewport {
                width: 100.0,
                height: 100.0,
                scale: 1.0,
            };
            let body = format!("{}<div></div>", "<p></p>".repeat(count));
            let mut document = new_document(&css, &body, viewport);
            let mut fonts = TestFonts::ahem();
            let diagnostics = document.update(&mut fonts.env());
            assert_eq!(lines(&document, "fill").len(), items, "{count}");
            assert_eq!(diagnostics.len(), 1 - items, "{diagnostics:?}");
        }
    }
}
