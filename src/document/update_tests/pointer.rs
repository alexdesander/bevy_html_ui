//! Hit testing after an update, and the properties that only the pointer reads.

use super::*;
use crate::paint::SCENES_BUILT;

#[test]
fn a_change_of_cursor_or_pointer_events_alone_restyles_but_lays_out_and_paints_nothing() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let paragraph = child_at(document.dom(), section(&document), &[0, 0]);
    let border_box = document.border_box(paragraph).unwrap();
    let (x, y) = (border_box.x + 1.0, border_box.y + 1.0);
    let changes = [
        ("cursor", "pointer"),
        ("pointer-events", "none"),
        ("cursor", "inherit"),
        ("pointer-events", "auto"),
        ("cursor", "not-allowed"),
    ];
    for (property, value) in changes {
        let revision = document.display_list().revision;
        document
            .dom_mut()
            .set_style_property(paragraph, property, value)
            .unwrap();
        let (work, computed) = update(&mut document, &mut fonts);
        assert!(work.styled > 0, "{property}: {value}");
        assert_eq!(
            (
                work.boxed,
                work.laid_out,
                work.shaped,
                work.broken,
                work.painted
            ),
            (0, 0, 0, 0, 0),
            "{property}: {value}"
        );
        assert!(computed.is_empty());
        assert_eq!(document.display_list().revision, revision);
        compare(&document, &sheets, &mut fonts).unwrap_or_else(|e| panic!("{value}: {e}"));
    }
    // The hit test reads the new styles from the kept scene.
    assert_eq!(document.cursor_at(x, y), crate::Cursor::NotAllowed);
    assert_eq!(document.hit_test(x, y), Some(paragraph));
    document
        .dom_mut()
        .set_style_property(paragraph, "pointer-events", "none")
        .unwrap();
    update(&mut document, &mut fonts);
    assert_ne!(document.hit_test(x, y), Some(paragraph));
}

#[test]
fn hit_testing_an_updated_document_builds_no_scene_and_a_stale_one_answers_from_its_last_layout() {
    let (mut document, mut fonts, _) = thousand_elements();
    let paragraph = child_at(document.dom(), section(&document), &[0, 0]);
    let border_box = document.border_box(paragraph).unwrap();
    let (x, y) = (border_box.x + 1.0, border_box.y + 1.0);
    let built = SCENES_BUILT.get();
    let hit = document.hit_test(x, y);
    let at = document.elements_at(x, y);
    document.cursor_at(x, y);
    assert_eq!(SCENES_BUILT.get(), built, "a hit test built a scene");
    assert_eq!(hit, Some(paragraph));
    assert_eq!(at.first().copied(), hit);
    // While an update is pending, the answer is from the last layout.
    document
        .dom_mut()
        .set_style_property(paragraph, "margin-left", "300px")
        .unwrap();
    document.update_layout(&mut fonts.env());
    let moved = document.border_box(paragraph).unwrap();
    assert_eq!(
        document.hit_test(moved.x + 1.0, moved.y + 1.0),
        Some(paragraph)
    );
    assert_ne!(document.hit_test(x, y), Some(paragraph));
    document.update(&mut fonts.env());
    let built = SCENES_BUILT.get();
    assert_eq!(
        document.hit_test(moved.x + 1.0, moved.y + 1.0),
        Some(paragraph)
    );
    assert_eq!(SCENES_BUILT.get(), built);
}
