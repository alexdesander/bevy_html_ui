//! Spatial navigation: the choice of the nearest element, and scrolling where
//! there is none.

use super::*;
use crate::{
    Rect,
    interact::spatial::{SCROLL_STEP, spatial_distance},
};

fn grid() -> Document {
    let mut cells = String::new();
    for row in 0..3 {
        for column in 0..3 {
            cells += &format!(
                "<div id=\"g{row}{column}\" tabindex=\"0\" style=\"left: {}px; top: {}px\"></div>",
                column * 60 + 10,
                row * 60 + 10
            );
        }
    }
    let mut document = new_document(
        "body { margin: 0 } div { position: absolute; width: 40px; height: 40px }",
        &cells,
        VIEWPORT,
    );
    document.paint();
    document
}

/// Where `nav` from the element `from` goes.
fn from(document: &mut Document, from: &str, to: Nav) -> String {
    let node = id(document, from);
    assert!(document.focus(node));
    nav(document, to);
    focused(document)
}

#[test]
fn spatial_navigation_on_a_grid_takes_the_neighbor_in_the_direction() {
    let mut document = grid();
    // From g11 (70..110 both ways) to the right: g12 is 20 px away in the
    // direction and level, 20 + 20 = 40; g02 and g22 are 20 px away and
    // 20 px across, 28.28 + 20 + 20 * 30 = 648.28.
    let g11 = Rect {
        x: 70.0,
        y: 70.0,
        width: 40.0,
        height: 40.0,
    };
    let at = |x: f32, y: f32| Rect { x, y, ..g11 };
    assert_eq!(
        spatial_distance(g11, at(130.0, 70.0), Nav::Right),
        Some(40.0)
    );
    let diagonal = spatial_distance(g11, at(130.0, 10.0), Nav::Right).unwrap();
    assert!((diagonal - 648.284).abs() < 0.01, "{diagonal}");
    assert_eq!(spatial_distance(g11, at(10.0, 70.0), Nav::Right), None);
    assert_eq!(from(&mut document, "g11", Nav::Right), "#g12");
    assert_eq!(from(&mut document, "g11", Nav::Left), "#g10");
    assert_eq!(from(&mut document, "g11", Nav::Up), "#g01");
    assert_eq!(from(&mut document, "g11", Nav::Down), "#g21");
    assert_eq!(from(&mut document, "g22", Nav::Up), "#g12");
    // Nothing further: focus stays.
    assert_eq!(from(&mut document, "g00", Nav::Up), "#g00");
    assert_eq!(from(&mut document, "g00", Nav::Left), "#g00");
    // With nothing focused an arrow focuses the first in Tab order.
    document.blur();
    nav(&mut document, Nav::Down);
    assert_eq!(focused(&document), "#g00");
    // Moves by navigation are visible and send the focus events.
    log(&mut document);
    nav(&mut document, Nav::Right);
    assert_eq!(
        log(&mut document),
        ["blur #g00", "focusout #g00", "focus #g01", "focusin #g01"]
    );
    assert_eq!(with(&document, ElementState::FOCUS_VISIBLE), ["#g01"]);
}

#[test]
fn spatial_navigation_weighs_rows_for_left_and_right_and_columns_for_up_and_down() {
    // From o (0, 0, 40, 40): a, level 60 px to the right, is 60 + 60 = 120;
    // b, 10 px right and 10 px down, is 14.14 + 10 + 10 * 30 = 324.14 to the
    // right but 14.14 + 10 + 10 * 2 = 44.14 down, where c, 60 px below, is
    // 120.
    let o = Rect {
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 40.0,
    };
    let at = |x: f32, y: f32| Rect { x, y, ..o };
    assert_eq!(spatial_distance(o, at(100.0, 0.0), Nav::Right), Some(120.0));
    let b = spatial_distance(o, at(50.0, 50.0), Nav::Right).unwrap();
    assert!((b - 324.142).abs() < 0.01, "{b}");
    let b = spatial_distance(o, at(50.0, 50.0), Nav::Down).unwrap();
    assert!((b - 44.142).abs() < 0.01, "{b}");
    // A candidate that overlaps in the direction counts the root of the
    // shared area against it: 0 - sqrt(20 * 20) = -20.
    assert_eq!(spatial_distance(o, at(20.0, 20.0), Nav::Down), Some(-20.0));
    let mut document = new_document(
        "body { margin: 0 } div { position: absolute; width: 40px; height: 40px }",
        "<div id=\"o\" tabindex=\"0\" style=\"left: 0; top: 0\"></div>\
         <div id=\"a\" tabindex=\"0\" style=\"left: 100px; top: 0\"></div>\
         <div id=\"b\" tabindex=\"0\" style=\"left: 50px; top: 50px\"></div>\
         <div id=\"c\" tabindex=\"0\" style=\"left: 0; top: 100px\"></div>",
        VIEWPORT,
    );
    document.paint();
    assert_eq!(from(&mut document, "o", Nav::Right), "#a");
    assert_eq!(from(&mut document, "o", Nav::Down), "#b");
}

#[test]
fn spatial_navigation_sees_boxes_where_their_transforms_put_them() {
    let mut document = new_document(
        "body { margin: 0 } div { position: absolute; width: 40px; height: 40px }",
        "<div id=\"o\" tabindex=\"0\" style=\"left: 10px; top: 10px\"></div>\
         <div id=\"t\" tabindex=\"0\" style=\"left: 10px; top: 100px; transform: translate(150px, -90px)\"></div>\
         <div id=\"r\" tabindex=\"0\" style=\"left: 300px; top: 10px\"></div>",
        VIEWPORT,
    );
    document.paint();
    // t shows at 160..200 x 10..50: 110 + 110 = 220 to the right, before r
    // (250 + 250 = 500); below o there is nothing.
    assert_eq!(from(&mut document, "o", Nav::Right), "#t");
    assert_eq!(from(&mut document, "o", Nav::Down), "#o");
    assert_eq!(from(&mut document, "r", Nav::Left), "#t");
}

#[test]
fn spatial_navigation_stays_in_its_scroll_container_scrolls_it_by_steps_then_moves_out() {
    let mut document = scroller();
    let s = id(&document, "s");
    assert_eq!(from(&mut document, "i0", Nav::Down), "#i1");
    assert_eq!(from(&mut document, "i1", Nav::Down), "#i2");
    // Focus moved by navigation brings i2 (100..150) into view.
    assert_eq!(document.scroll_offset(s), Some((0.0, 50.0)));
    // From the last item the container scrolls: 40, 80, 120, then its end
    // at 150, sending `scroll` each time at the frame.
    let i4 = id(&document, "i4");
    document.focus(i4);
    document.scroll_to(s, 0.0, 0.0);
    document.paint();
    flush(&mut document);
    log(&mut document);
    for offset in [40.0, 80.0, 120.0, 150.0] {
        nav(&mut document, Nav::Down);
        document.paint();
        assert_eq!(focused(&document), "#i4");
        assert_eq!(document.scroll_offset(s), Some((0.0, offset)));
        assert!(
            log(&mut document).is_empty(),
            "`scroll` waits for the frame"
        );
        flush(&mut document);
        assert_eq!(log(&mut document), ["scroll #s"]);
    }
    assert_eq!(SCROLL_STEP, 40.0);
    // At its end the search moves out of it: i4 shows at 50..100, #out at
    // 150.
    nav(&mut document, Nav::Down);
    assert_eq!(focused(&document), "#out");
    // From outside, the items count where they show.
    nav(&mut document, Nav::Up);
    assert_eq!(focused(&document), "#i4");
    document.paint();
    assert_fresh_with_focus(&document, SCROLLER_CSS);
}

#[test]
fn spatial_navigation_sees_inline_links_where_their_container_scrolls_them() {
    let mut document = new_document(
        "body { margin: 0 } #s { overflow: auto; width: 200px; height: 100px } #s div { height: 50px } \
         #out { height: 20px; margin-top: 20px }",
        "<div id=\"s\"><div><a id=\"a0\" href=\"#\">x</a></div><div><a id=\"a1\" href=\"#\">x</a></div>\
         <div><a id=\"a2\" href=\"#\">x</a></div><div><a id=\"a3\" href=\"#\">x</a></div></div>\
         <div id=\"out\" tabindex=\"0\"></div>",
        VIEWPORT,
    );
    document.paint();
    let s = id(&document, "s");
    document.scroll_to(s, 0.0, 60.0);
    document.paint();
    // Scrolled by 60 px, a3 shows at 90 and a2 at 40, above #out at 120;
    // unscrolled, a2 would be at 100 and a3 at 150, below it.
    assert_eq!(from(&mut document, "out", Nav::Up), "#a3");
}

#[test]
fn spatial_navigation_moves_out_of_nested_scroll_containers_one_at_a_time() {
    let mut document = new_document(
        "body { margin: 0 } #outer, #inner { overflow: auto } #outer { height: 100px } \
         #inner { height: 40px } .i { height: 30px }",
        "<div id=\"outer\"><div id=\"inner\"><div class=\"i\" id=\"a\" tabindex=\"0\"></div>\
         <div class=\"i\" id=\"b\" tabindex=\"0\"></div></div><div class=\"i\" id=\"c\" tabindex=\"0\"></div>\
         <div class=\"i\"></div><div class=\"i\"></div><div class=\"i\" id=\"d\" tabindex=\"0\"></div></div>\
         <div class=\"i\" id=\"e\" tabindex=\"0\"></div>",
        VIEWPORT,
    );
    document.paint();
    let (outer, inner) = (id(&document, "outer"), id(&document, "inner"));
    assert_eq!(document.scroll_range(inner), Some((0.0, 20.0)));
    assert_eq!(document.scroll_range(outer), Some((0.0, 60.0)));
    // The inner container scrolls to its end first; then the search moves
    // out to the outer one, where c (40..70) is the nearest below.
    assert_eq!(from(&mut document, "a", Nav::Down), "#b");
    // Focus moved by navigation brings b (30..60) into view.
    assert_eq!(document.scroll_offset(inner), Some((0.0, 20.0)));
    document.scroll_to(inner, 0.0, 0.0);
    document.paint();
    nav(&mut document, Nav::Down);
    document.paint();
    assert_eq!(focused(&document), "#b");
    assert_eq!(document.scroll_offset(inner), Some((0.0, 20.0)));
    nav(&mut document, Nav::Down);
    assert_eq!(focused(&document), "#c");
    // From c, d (130..160) is in the outer container: it wins over e,
    // outside it, though e (100..130) is nearer.
    nav(&mut document, Nav::Down);
    assert_eq!(focused(&document), "#d");
    // Brought into view, as little as shows it.
    assert_eq!(document.scroll_offset(outer), Some((0.0, 60.0)));
    document.scroll_to(outer, 0.0, 0.0);
    document.paint();
    // From d the outer container scrolls to its end before e is taken.
    for offset in [40.0, 60.0] {
        nav(&mut document, Nav::Down);
        document.paint();
        assert_eq!(focused(&document), "#d");
        assert_eq!(document.scroll_offset(outer), Some((0.0, offset)));
    }
    nav(&mut document, Nav::Down);
    assert_eq!(focused(&document), "#e");
}
