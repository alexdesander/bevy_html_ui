//! When the revision of the display list changes.

use super::*;

#[test]
fn an_unchanged_document_keeps_its_revision_and_paints_nothing() {
    let mut document = painted(
        "#a { background: red; height: 5px }",
        "<div id=\"a\">ab</div>",
    );
    let (revision, painted) = (document.display_list().revision, document.work().painted);
    assert_eq!((revision, painted), (1, 1));
    document.paint();
    assert_eq!(document.work().painted, painted);
    assert_eq!(document.display_list().revision, revision);
    // A change that paints the same builds a list with the same revision.
    let a = document.dom().element_by_id("a").unwrap();
    document
        .dom_mut()
        .set_attribute(a, "style", "z-index: 5")
        .unwrap();
    document.paint();
    assert_eq!(document.work().painted, painted + 1);
    assert_eq!(document.display_list().revision, revision);
    // Other glyphs and another color of the text change the content.
    let text = document.dom().first_child(a).unwrap();
    document.dom_mut().set_text(text, "pb").unwrap();
    document.paint();
    assert_eq!(document.display_list().revision, revision + 1);
    document
        .dom_mut()
        .set_attribute(a, "style", "color: blue")
        .unwrap();
    document.paint();
    assert_eq!(document.display_list().revision, revision + 2);
}

#[test]
fn a_new_scale_moves_the_revision_also_where_no_item_shows_it() {
    let mut document = painted("", "ab");
    let revision = document.display_list().revision;
    let items = document.display_list().items.clone();
    // The size rounds to the same pixels and the text item is at 0 0.
    document.set_viewport(Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0001,
    });
    document.paint();
    assert_eq!(document.display_list().items, items);
    assert_eq!(document.display_list().size, (800, 600));
    assert_eq!(document.display_list().revision, revision + 1);
}

#[test]
fn a_resized_viewport_paints_anew_and_layout_alone_leaves_the_list_to_update() {
    let mut document = painted(
        "#a { background: red; height: 5px }",
        "<div id=\"a\"></div>",
    );
    let (revision, painted) = (document.display_list().revision, document.work().painted);
    document.set_viewport(Viewport {
        width: 400.0,
        height: 300.0,
        scale: 1.0,
    });
    document.lay_out();
    // Layout alone does not paint, so the list is still the old one.
    assert_eq!(document.work().painted, painted);
    assert_eq!(document.display_list().size, (800, 600));
    document.paint();
    assert_eq!(document.work().painted, painted + 1);
    assert_eq!(document.display_list().size, (400, 300));
    assert_eq!(lines(&document, "fill"), ["fill div#a 0 0 400 5 #ff0000ff"]);
    assert_eq!(document.display_list().revision, revision + 1);
    // At the first size again the content is new again, and so the revision.
    document.set_viewport(Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    });
    document.paint();
    assert_eq!(document.display_list().revision, revision + 2);
}
