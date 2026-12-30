//! The debug highlight, drawn above the document.

use super::*;

#[test]
fn debug_highlight_splices_unclipped_boxes_and_clears_on_removal() {
    let (mut document, mut fonts, _) = updated(
        "body { margin: 0 } section { overflow: hidden; width: 10px; height: 10px } \
         div { width: 20px; height: 20px; margin: 4px; border: 2px solid; padding: 3px; background: red }",
        "<section><div id=a></div><div id=b></div></section>",
    );
    let [a, b] = ["a", "b"].map(|id| document.dom().element_by_id(id).unwrap());
    let count = document.display_list().items.len();
    assert_eq!(update(&mut document, &mut fonts).0, Work::default());
    for target in [Some(a), Some(b), None, Some(b)] {
        let from = document.display_list().revision;
        document.set_debug_highlight(target.map(|node| (node, None)));
        assert_eq!(
            update(&mut document, &mut fonts).0,
            Work {
                painted: 1,
                ..Work::default()
            }
        );
        let list = document.display_list();
        assert_eq!(list.change.as_ref().unwrap().from, from);
        assert!(list.same_content(&document.whole_display_list()));
        let mut colors = Vec::new();
        for item in &list.items[count..] {
            let Item::Fill {
                color,
                clip: None,
                node,
                ..
            } = item
            else {
                panic!("{item:?}")
            };
            assert_eq!(Some(node.node()), target);
            colors.push(*color);
        }
        colors.dedup();
        if target.is_some() {
            assert_eq!(
                colors,
                [
                    [111, 168, 220, 168],
                    [147, 196, 125, 140],
                    [255, 229, 153, 168],
                    [246, 178, 107, 168]
                ]
            );
        } else {
            assert!(colors.is_empty());
        }
        assert_eq!(update(&mut document, &mut fonts).0, Work::default());
    }
    document.dom_mut().remove(b);
    document.update(&mut fonts.env());
    assert_eq!(document.debug_highlight(), None);
    assert!(
        document
            .display_list()
            .same_content(&document.whole_display_list())
    );
}

#[test]
fn debug_highlight_on_a_text_node_or_the_same_target_does_no_work() {
    let (mut document, mut fonts, _) = updated("div { padding: 1px }", "<div id=a>a</div>");
    let a = document.dom().element_by_id("a").unwrap();
    let text = document.dom().first_child(a).unwrap();
    document.set_debug_highlight(Some((text, None)));
    assert_eq!(document.debug_highlight(), None);
    assert_eq!(update(&mut document, &mut fonts).0, Work::default());
    document.set_debug_highlight(Some((a, None)));
    assert_eq!(update(&mut document, &mut fonts).0.painted, 1);
    let list = document.display_list().clone();
    document.set_debug_highlight(Some((a, None)));
    assert_eq!(update(&mut document, &mut fonts).0, Work::default());
    assert_eq!(document.display_list().revision, list.revision);
}

#[test]
fn debug_highlight_follows_layout_repaints_and_display_changes_of_its_element() {
    let (mut document, mut fonts, _) = updated(
        "body { margin: 0 } div { width: 20px; height: 10px; padding: 2px; background: blue } \
         .wide { width: 50px } .red { background: red } .none { display: none }",
        "<div id=a></div><div id=b></div>",
    );
    let [a, b] = ["a", "b"].map(|id| document.dom().element_by_id(id).unwrap());
    document.set_debug_highlight(Some((a, None)));
    document.update(&mut fonts.env());
    let content = |document: &Document| {
        let list = document.display_list();
        assert!(list.same_content(&document.whole_display_list()));
        list.items.iter().find_map(|item| match item {
            Item::Fill {
                rect,
                color: [111, 168, 220, 168],
                ..
            } => Some(rect.width),
            _ => None,
        })
    };
    assert_eq!(content(&document), Some(20.));
    // Only another element is painted again.
    document.dom_mut().add_class(b, "red").unwrap();
    assert_eq!(update(&mut document, &mut fonts).0.laid_out, 0);
    assert_eq!(content(&document), Some(20.));
    document.dom_mut().add_class(a, "wide").unwrap();
    document.update(&mut fonts.env());
    assert_eq!(content(&document), Some(50.));
    document.dom_mut().add_class(a, "none").unwrap();
    document.update(&mut fonts.env());
    assert_eq!(content(&document), None);
    assert_eq!(document.debug_highlight(), Some((a, None)));
    document.dom_mut().remove_class(a, "none").unwrap();
    document.update(&mut fonts.env());
    assert_eq!(content(&document), Some(50.));
}
