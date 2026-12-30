//! The scroll keys, the wheel, focus that scrolls into view, and `scroll`
//! events.

use super::*;

#[test]
fn scroll_changes_send_scroll_at_the_element_and_for_the_viewport_at_the_document() {
    let mut document = scroller();
    let s = id(&document, "s");
    document.scroll_to(s, 0.0, 30.0);
    flush(&mut document);
    assert_eq!(log(&mut document), ["scroll #s"]);
    let mut document = new_document(
        "html { overflow: auto } body { margin: 0 } div { height: 1000px }",
        "<div></div>",
        VIEWPORT,
    );
    document.paint();
    let html = document.dom().document_element().unwrap();
    document.scroll_to(html, 0.0, 100.0);
    flush(&mut document);
    let events = document.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::Scroll);
    assert_eq!(events[0].target, document.dom().root());
}

const KEYS_CSS: &str = "html { overflow: auto } body { margin: 0 } \
    #s { width: 200px; height: 200px; overflow: auto } #s div { height: 2000px } #after { height: 1000px }";

#[test]
fn page_keys_home_and_end_scroll_the_focused_scroller_or_the_viewport_and_arrows_only_by_navigation()
 {
    let mut document = new_document(
        KEYS_CSS,
        "<div id=\"s\" tabindex=\"0\"><div></div></div><div id=\"after\"></div>",
        VIEWPORT,
    );
    document.paint();
    let (s, html) = (id(&document, "s"), document.scroller().unwrap());
    let none = Modifiers::default();
    let offset = |document: &Document, node| document.scroll_offset(node).unwrap().1;
    // With nothing focused, the viewport: a page of 300 px is 262.
    handle(&mut document, key(Key::PageDown, none));
    document.paint();
    assert_eq!(offset(&document, html), 262.0);
    handle(&mut document, key(Key::End, none));
    document.paint();
    assert_eq!(offset(&document, html), 900.0);
    handle(&mut document, key(Key::Home, none));
    document.paint();
    assert_eq!(offset(&document, html), 0.0);
    assert!(document.focus(s));
    // An arrow key scrolls only as the navigation action made of it.
    handle(&mut document, key(Key::ArrowDown, none));
    document.paint();
    assert_eq!(offset(&document, s), 0.0);
    handle(&mut document, Input::Navigate(Nav::Down));
    document.paint();
    assert_eq!(offset(&document, s), 40.0);
    handle(&mut document, key(Key::PageDown, none));
    document.paint();
    assert_eq!(offset(&document, s), 40.0 + 175.0);
    handle(&mut document, key(Key::PageUp, none));
    document.paint();
    assert_eq!(offset(&document, s), 40.0);
    // With Control held, nothing.
    let ctrl = Modifiers { ctrl: true, ..none };
    handle(&mut document, key(Key::End, ctrl));
    document.paint();
    assert_eq!(offset(&document, s), 40.0);
    handle(&mut document, key(Key::End, none));
    document.paint();
    assert_eq!(offset(&document, s), 1800.0);
    // At its end, the next scroller out moves.
    handle(&mut document, key(Key::PageDown, none));
    document.paint();
    assert_eq!(
        (offset(&document, s), offset(&document, html)),
        (1800.0, 262.0)
    );
    log(&mut document);
    frame(&mut document);
    assert_eq!(log(&mut document), ["scroll ?", "scroll #s"]);
}

const LIST_CSS: &str = "body { margin: 0 } #s { width: 200px; height: 100px; overflow: auto } \
    #s div { height: 50px }";

#[test]
fn focus_by_tab_scrolls_into_view_as_little_as_shows_it_and_focus_by_pointer_or_rust_does_not() {
    let items: String = (0..5)
        .map(|n| format!("<div id=\"i{n}\" tabindex=\"0\"></div>"))
        .collect();
    let mut document = new_document(LIST_CSS, &format!("<div id=\"s\">{items}</div>"), VIEWPORT);
    document.paint();
    let s = id(&document, "s");
    for _ in 0..3 {
        handle(&mut document, Input::Navigate(Nav::Next));
    }
    document.paint();
    assert_eq!(document.focused(), Some(id(&document, "i2")));
    // i2 at 100..150 shows at the bottom of 100 px.
    assert_eq!(document.scroll_offset(s), Some((0.0, 50.0)));
    // Scrolled to 30, a press on i0, shown at -30..20, does not scroll.
    document.scroll_to(s, 0.0, 30.0);
    document.paint();
    down(&mut document, 10.0, 5.0, 1);
    up(&mut document, 10.0, 5.0);
    document.paint();
    assert_eq!(document.focused(), Some(id(&document, "i0")));
    assert_eq!(document.scroll_offset(s), Some((0.0, 30.0)));
    // Nor does focus from Rust on i4, below the box.
    assert!(document.focus(id(&document, "i4")));
    document.paint();
    assert_eq!(document.scroll_offset(s), Some((0.0, 30.0)));
    // Shift+Tab to i3 (150..200) scrolls to show its bottom.
    handle(&mut document, Input::Navigate(Nav::Previous));
    document.paint();
    assert_eq!(document.scroll_offset(s), Some((0.0, 100.0)));
}

#[test]
fn scroll_into_view_leaves_a_scroller_outside_an_absolute_boxs_containing_block() {
    for (position, scrolls) in [("static", false), ("relative", true)] {
        let mut document = new_document(
            &format!(
                "html {{ overflow: auto }} body {{ margin: 0 }} \
                 #s {{ position: {position}; width: 100px; height: 100px; overflow: auto }} \
                 #tall {{ height: 500px }} #abs {{ position: absolute; left: 0; top: 400px; width: 10px; height: 10px }}"
            ),
            "<div id=\"s\"><div id=\"tall\"></div><div id=\"abs\"></div></div>",
            VIEWPORT,
        );
        document.paint();
        let (s, abs) = (id(&document, "s"), id(&document, "abs"));
        let html = document.scroller().unwrap();
        let chain = document.scroll_chain(abs);
        assert_eq!(chain.last(), Some(&html), "{position}");
        assert_eq!(chain.contains(&s), scrolls, "{position}");
        document.scroll_into_view(abs);
        document.paint();
        let moved = document.scroll_offset(s) != Some((0.0, 0.0));
        assert_eq!(moved, scrolls, "{position}");
    }
}

#[test]
fn the_wheel_ignores_deltas_that_are_not_finite_and_scrolls_nothing_that_cannot_move() {
    let (mut document, s) = bar_document(BAR_CSS);
    let (x, y) = (50.0, 50.0);
    for (dx, dy) in [(f32::NAN, f32::INFINITY), (100.0, 0.0), (0.0, -40.0)] {
        handle(&mut document, Input::Wheel { x, y, dx, dy });
        document.paint();
        assert_eq!(document.scroll_offset(s), Some((0.0, 0.0)), "{dx} {dy}");
    }
    let (dx, dy) = (0.0, 40.0);
    handle(&mut document, Input::Wheel { x, y, dx, dy });
    document.paint();
    assert_eq!(document.scroll_offset(s), Some((0.0, 40.0)));
}
