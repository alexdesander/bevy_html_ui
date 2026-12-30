//! How a composition is painted.

use super::*;
use crate::{Owner, paint::Item, test_support::TestFonts};

#[test]
fn textarea_composition_underlines_scroll_with_their_lines() {
    let (mut document, field) =
        field_document("<textarea id=t style='display:block; font:20px Ahem'></textarea>");
    preedit(&mut document, "aa\r\nbb\ncc", Some((9, 9)));
    document.paint();
    assert_eq!(document.dom().value(field).as_deref(), Some("aa\nbb\ncc"));
    assert_eq!(document.dom().selection_range(field), Some((8, 8)));
    assert_eq!(document.scroll_offset(field), Some((0., 18.)));
    let caret = document.ime_field().unwrap().caret;
    assert_eq!((caret.y, caret.height), (25., 20.));
    let lines: Vec<_> = document
        .display_list()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Fill {
                node, rect, clip, ..
            } if *node == Owner::composition_of(field) => {
                assert!(clip.is_some());
                Some(rect.y)
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines, [22., 42., 62.]);
}

#[test]
fn a_composition_is_underlined_on_the_lines_a_new_white_space_gives_it() {
    let (mut document, field) =
        field_document("<textarea id=t cols=4 rows=4 style='font: 20px Ahem'>ab </textarea>");
    document.set_selection_range(field, 3, 3);
    preedit(&mut document, "kl mn op", None);
    for (space, lines) in [
        ("pre-wrap", 3),
        ("nowrap", 1),
        ("pre-line", 3),
        ("pre", 1),
        ("normal", 3),
    ] {
        document
            .dom_mut()
            .set_attribute(
                field,
                "style",
                &format!("font: 20px Ahem; white-space: {space}"),
            )
            .unwrap();
        document.paint();
        let underlines = document.display_list().items.iter().filter(
            |item| matches!(item, Item::Fill { node, .. } if *node == Owner::composition_of(field)),
        );
        assert_eq!(underlines.count(), lines, "{space}");
        assert_eq!(
            document.dom().editor(field).unwrap().composition,
            Some((3, 11))
        );
    }
}

#[test]
fn composition_and_selected_clause_are_underlined_in_the_text_color() {
    let (mut document, field) =
        field_document("<input id=t style='color: #123456; caret-color: red'>");
    let start = caret(&document, field).unwrap().0;
    preedit(&mut document, "abcd", Some((1, 3)));
    document.paint();
    let lines: Vec<_> = document
        .display_list()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Fill {
                node, rect, color, ..
            } if *node == Owner::composition_of(field) => {
                assert_eq!(*color, [0x12, 0x34, 0x56, 255]);
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (lines[0].x, lines[0].width, lines[0].height),
        (start, 80.0, 1.0)
    );
    assert_eq!(
        (lines[1].x, lines[1].width, lines[1].height),
        (start + 20.0, 40.0, 2.0)
    );
    assert_eq!(lines[0].y, lines[1].y + 1.0);
    assert_eq!(caret(&document, field), None);
    let list = dump::display_list(&document);
    assert_eq!(list.matches(" composition ").count(), 2);
    assert!(!list.contains("::selection "));
    preedit(&mut document, "abcd", Some((2, 2)));
    document.paint();
    assert_eq!(caret(&document, field).unwrap().0, start + 40.0);
    assert_eq!(
        dump::display_list(&document)
            .matches(" composition ")
            .count(),
        1
    );
    handle(&mut document, Input::Commit("abcd".into()));
    document.paint();
    assert!(!dump::display_list(&document).contains(" composition "));
}

#[test]
fn composition_underlines_stay_visible_when_a_fallback_font_is_taller_than_the_field() {
    use parley::fontique::Blob;

    let mut fonts = TestFonts::ahem();
    let cjk = include_bytes!("../../../../tests/fixtures/fonts/NotoSansCJKjp-subset.otf");
    fonts
        .fonts
        .collection
        .register_fonts(Blob::new(std::sync::Arc::new(cjk)), None);
    let mut document = new_document(
        SHEET,
        "<input id=t style='font-family: Ahem, Noto Sans CJK JP; padding: 0; margin-top: 37px'>",
        VIEWPORT,
    );
    document.update(&mut fonts.env());
    let field = document.dom().element_by_id("t").unwrap();
    assert!(document.focus(field));
    let normal = document.ime_field().unwrap().caret.height;
    preedit(&mut document, "骨直", Some((0, "骨".len())));
    document.update(&mut fonts.env());
    let root = document.field_root(field).unwrap();
    let line = document.boxes.get(root).rect.unwrap();
    let caret = document.ime_field().unwrap().caret;
    let list = document.display_list();
    let mut lines = Vec::new();
    for item in &list.items {
        if let Item::Fill {
            node, rect, clip, ..
        } = item
            && *node == Owner::composition_of(field)
        {
            let visible = list.clips[clip.unwrap() as usize].rect;
            assert!(normal <= visible.height && line.height > visible.height);
            assert_eq!((caret.y, caret.height), (visible.y, visible.height));
            assert_eq!(line.y + line.height / 2.0, visible.y + visible.height / 2.0);
            lines.push((visible.y + visible.height - rect.y, rect.height));
        }
    }
    assert_eq!(lines, [(1.0, 1.0), (2.0, 2.0)]);
}

#[test]
fn a_composition_underline_is_cut_off_with_the_bottom_of_its_field() {
    let mut document = new_document(
        SHEET,
        "<div style='overflow: hidden; height: 15px'><input id=t style='padding: 0; border: 0'></div>",
        VIEWPORT,
    );
    document.paint();
    let field = document.dom().element_by_id("t").unwrap();
    assert!(document.focus(field));
    preedit(&mut document, "ab", Some((2, 2)));
    document.paint();
    let line = document
        .boxes
        .get(document.field_root(field).unwrap())
        .rect
        .unwrap();
    let list = document.display_list();
    let (underline, clip) = list
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fill {
                node, rect, clip, ..
            } if *node == Owner::composition_of(field) => {
                Some((*rect, list.clips[clip.unwrap() as usize].rect))
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(underline.y + underline.height, line.y + line.height);
    assert!(underline.y >= clip.y + clip.height);
}

#[test]
fn a_restyled_field_repaints_its_underline_in_the_new_color() {
    let (mut document, field) = field_document("<input id=t style='color: #123456'>");
    preedit(&mut document, "ab", Some((2, 2)));
    document.paint();
    document
        .dom_mut()
        .set_style_property(field, "color", "#654321")
        .unwrap();
    document.paint();
    let colors: Vec<_> = document
        .display_list()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Fill { node, color, .. } if *node == Owner::composition_of(field) => Some(*color),
            _ => None,
        })
        .collect();
    assert_eq!(colors, [[0x65, 0x43, 0x21, 255]]);
}
