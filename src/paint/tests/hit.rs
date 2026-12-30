//! Hit testing.

use super::*;
use crate::{css::values::Display, html};

#[test]
fn cursor_at_gives_the_cursor_of_the_element_hit_with_auto_as_default() {
    use crate::Cursor;
    let document = painted(
        "div { width: 50px; height: 20px } #a { cursor: pointer } #c { pointer-events: none; cursor: move } \
         span { cursor: text }",
        "<div id=\"a\"><span>t</span></div><div id=\"b\"></div><div id=\"c\"></div>",
    );
    for (x, y, cursor) in [
        (30.0, 5.0, Cursor::Pointer),
        (2.0, 5.0, Cursor::Text),
        (10.0, 25.0, Cursor::Default),
        (10.0, 45.0, Cursor::Default),
        (300.0, 300.0, Cursor::Default),
        (f32::NAN, 5.0, Cursor::Default),
    ] {
        assert_eq!(document.cursor_at(x, y), cursor, "{x} {y}");
    }
    // The body is below the box with `pointer-events: none`.
    assert_eq!(document.hit_test(10.0, 45.0), document.dom().body());
    assert_eq!(
        document.hit_test(300.0, 300.0),
        document.dom().document_element()
    );
    // The cursor of the root element applies to the whole document.
    let document = painted("html { cursor: grab }", "<div>x</div>");
    assert_eq!(document.cursor_at(400.0, 400.0), Cursor::Grab);
    // A pseudo-element hit gives its own, which it inherits otherwise.
    let document = painted(
        "div { cursor: move } div::before { content: 'ab'; cursor: help } \
         div::after { content: 'c' }",
        "<div>x</div>",
    );
    let div = document
        .dom()
        .body()
        .and_then(|body| document.dom().first_child(body));
    assert_eq!(document.hit_test(5.0, 5.0), div);
    assert_eq!(document.cursor_at(5.0, 5.0), Cursor::Help);
    assert_eq!(document.cursor_at(25.0, 5.0), Cursor::Move);
    assert_eq!(document.cursor_at(35.0, 5.0), Cursor::Move);
    let empty = Document::new(crate::Dom::new());
    assert_eq!(empty.hit_test(1.0, 1.0), None);
    assert_eq!(empty.cursor_at(1.0, 1.0), Cursor::Default);
}

#[test]
fn elements_at_finds_only_the_root_element_where_nothing_is_laid_out_or_the_point_is_not_finite() {
    let source = "<!DOCTYPE html>\n<html><head></head><body><div>x</div></body></html>";
    let document = Document::new(html::parse(source).unwrap().dom);
    let html = document.dom().document_element().unwrap();
    assert_eq!(document.elements_at(0.0, 0.0), [html]);
    let document = painted("div { height: 10px }", "<div>x</div>");
    let html = document.dom().document_element().unwrap();
    for (x, y) in [
        (f32::NAN, 0.0),
        (0.0, f32::NAN),
        (f32::INFINITY, 0.0),
        (f32::NEG_INFINITY, f32::NEG_INFINITY),
    ] {
        assert_eq!(document.elements_at(x, y), [html], "{x} {y}");
    }
    assert!(document.elements_at(1.0, 1.0).len() > 1);
}

/// A random body of up to 30 elements that overlap, stack, clip and
/// hide one another, every length a whole px so that nothing snaps.
fn random_paint_body(random: &mut Random) -> String {
    const PROPERTIES: &[(&str, &[&str])] = &[
        (
            "display",
            &[
                "block",
                "inline",
                "inline-block",
                "flex",
                "inline-flex",
                "none",
            ],
        ),
        ("position", &["static", "relative", "absolute", "fixed"]),
        ("z-index", &["auto", "-1", "0", "1", "2"]),
        (
            "background",
            &[
                "red",
                "blue",
                "green",
                "transparent",
                "rgba(0, 0, 255, 0.5)",
            ],
        ),
        ("border", &["0", "2px solid", "3px solid transparent"]),
        ("width", &["auto", "10px", "30px", "60px"]),
        ("height", &["auto", "10px", "30px", "60px"]),
        ("margin", &["0", "5px", "-10px", "0 -20px"]),
        ("padding", &["0", "3px"]),
        ("top", &["auto", "0", "5px", "-7px"]),
        ("left", &["auto", "0", "12px", "-5px"]),
        ("overflow", &["visible", "hidden", "clip"]),
        ("visibility", &["visible", "hidden"]),
    ];
    let mut out = String::new();
    let mut open = Vec::new();
    for _ in 0..random.below(30) {
        match random.below(8) {
            0 | 1 if !open.is_empty() => {
                out.push_str(&format!("</{}>", open.pop().unwrap_or("div")));
            }
            2 => out.push_str(random.pick(&["ab", "c d", " "])),
            _ => {
                let tag = random.pick(&["div", "div", "span"]);
                let background = random.pick(&["red", "blue", "green"]);
                let mut style = format!("background: {background}; ");
                for _ in 0..random.below(7) {
                    let (name, values) = PROPERTIES[random.below(PROPERTIES.len())];
                    style.push_str(&format!("{name}: {}; ", random.pick(values)));
                }
                out.push_str(&format!("<{tag} style=\"{style}\">"));
                open.push(tag);
            }
        }
    }
    while let Some(tag) = open.pop() {
        out.push_str(&format!("</{tag}>"));
    }
    out
}

/// Whether the element `node` holds text or inline-level elements.
fn holds_inline(document: &Document, node: NodeId) -> bool {
    let dom = document.dom();
    dom.children(node).any(|child| match dom.kind(child) {
        Some(crate::NodeKind::Text(_)) => true,
        _ => document.style(child).is_some_and(|style| {
            matches!(
                style.display,
                Display::Inline | Display::InlineBlock | Display::InlineFlex
            )
        }),
    })
}

#[test]
fn the_items_covering_a_point_name_their_elements_in_the_order_elements_at_finds_them() {
    let mut random = Random::new(1);
    let mut checked = 0;
    for _ in 0..300 {
        let body = random_paint_body(&mut random);
        let document = painted("", &body);
        let list = document.display_list();
        let canvas = document.dom().body();
        for y in (0..200).step_by(7) {
            for x in (0..200).step_by(7) {
                let (px, py) = (x as f32, y as f32);
                let inside = |rect: &Rect| {
                    rect.x <= px
                        && px < rect.x + rect.width
                        && rect.y <= py
                        && py < rect.y + rect.height
                };
                let mut painted: Vec<NodeId> = Vec::new();
                for (index, item) in list.items.iter().enumerate() {
                    let (node, rect, clip) = match item {
                        Item::Fill {
                            node, rect, clip, ..
                        }
                        | Item::Image {
                            node, rect, clip, ..
                        }
                        | Item::Border {
                            node, rect, clip, ..
                        } => (node.node(), rect, clip),
                        // Shadows take no part in hit testing.
                        Item::Shadow { .. }
                        | Item::Text { .. }
                        | Item::BeginGroup { .. }
                        | Item::EndGroup => continue,
                    };
                    // The canvas covers more than its element's box.
                    if index == 0 && Some(node) == canvas {
                        continue;
                    }
                    let clipped = clip
                        .and_then(|clip| list.clips.get(clip as usize))
                        .map(|clip| clip.rect)
                        .is_some_and(|clip| !inside(&clip));
                    if inside(rect) && !clipped {
                        painted.retain(|&other| other != node);
                        painted.push(node);
                    }
                }
                let hit = document.elements_at(px, py);
                let report = || {
                    format!(
                        "{body}\nat {x} {y}: painted {painted:?} (bottom first), hit {hit:?}\n{}",
                        dump::display_list(&document)
                    )
                };
                assert!(
                    painted.iter().all(|node| hit.contains(node)),
                    "{}",
                    report()
                );
                // An element is also hit on its line boxes and its text,
                // which no item of its own paints, so only elements
                // without inline content keep the items' order: topmost
                // first, as a subsequence of what is hit there.
                let ordered: Vec<NodeId> = painted
                    .iter()
                    .rev()
                    .copied()
                    .filter(|&node| !holds_inline(&document, node))
                    .collect();
                let mut rest = hit.iter();
                for node in &ordered {
                    assert!(rest.any(|other| other == node), "{}", report());
                }
                checked += usize::from(ordered.len() > 1);
            }
        }
    }
    // There were enough points where items overlap for the order to matter.
    assert!(checked > 3_000, "{checked}");
}
