//! Scrollbars: thumb drags, track presses, and the states of the parts.

use super::*;
use crate::{
    interact::scroll::PAGE_FRACTION,
    layout::{Axis, ScrollbarHit, ScrollbarPart},
    paint::Item,
};

#[test]
fn a_thumb_drag_scrolls_in_proportion_without_pointer_events_and_its_release_goes_to_the_container()
{
    let (mut document, s) = bar_document(BAR_CSS);
    move_to(&mut document, 192.0, 30.0);
    down(&mut document, 192.0, 30.0, 1);
    log(&mut document);
    let held = ScrollbarPart {
        hover: Some(THUMB),
        active: Some(THUMB),
    };
    assert_eq!(document.scrollbar_part(s), held);
    // Held 30 px into the thumb: 50 px down moves it to 50 of 160, which
    // is 250 of 800.
    for (x, y, offset) in [
        (192.0, 80.0, 250.0),
        // Off the bar and the box, it still follows along its axis.
        (350.0, 50.0, 100.0),
        // Past the end, it stops there.
        (192.0, 400.0, 800.0),
    ] {
        move_to(&mut document, x, y);
        document.paint();
        assert_eq!(document.scroll_offset(s), Some((0.0, offset)), "at {y}");
        assert!(log(&mut document).is_empty(), "no pointer events");
        assert!(with(&document, ElementState::HOVER).contains(&"#s".to_owned()));
        assert_eq!(document.scrollbar_part(s), held);
    }
    up(&mut document, 192.0, 400.0);
    assert_eq!(
        log(&mut document),
        [
            "pointerup #s",
            "pointerout #s",
            "pointerleave #s",
            "pointerleave body",
            "pointerover html"
        ]
    );
    assert_eq!(document.scrollbar_part(s), ScrollbarPart::default());
    frame(&mut document);
    assert_eq!(log(&mut document), ["scroll #s"]);
}

#[test]
fn the_release_of_a_scrollbar_whose_container_was_removed_goes_to_the_element_under_the_pointer() {
    let (mut document, s) = bar_document(BAR_CSS);
    down(&mut document, 192.0, 30.0, 1);
    document.dom_mut().remove(s);
    document.paint();
    log(&mut document);
    up(&mut document, 192.0, 30.0);
    let ups: Vec<_> = log(&mut document)
        .into_iter()
        .filter(|event| event.starts_with("pointerup"))
        .collect();
    assert_eq!(ups, ["pointerup html"]);
}

#[test]
fn a_track_press_pages_once_toward_the_pointer_by_a_page_less_chromiums_overlap() {
    let (mut document, s) = bar_document(BAR_CSS);
    assert_eq!(PAGE_FRACTION, 0.875);
    down(&mut document, 192.0, 180.0, 1);
    let after = ScrollbarHit::Track {
        axis: VERTICAL,
        before: false,
    };
    assert_eq!(document.scrollbar_part(s).active, Some(after));
    document.paint();
    assert_eq!(document.scroll_offset(s), Some((0.0, 175.0)));
    // Held, it does not page again, and moves do not scroll.
    move_to(&mut document, 192.0, 190.0);
    move_to(&mut document, 192.0, 185.0);
    document.paint();
    assert_eq!(document.scroll_offset(s), Some((0.0, 175.0)));
    up(&mut document, 192.0, 185.0);
    assert!(
        log(&mut document).ends_with(&["pointerdown #s".to_owned(), "pointerup #s".to_owned()])
    );
    // The thumb is at 35..75 now: a press above it pages up.
    down(&mut document, 192.0, 25.0, 1);
    up(&mut document, 192.0, 25.0);
    document.paint();
    assert_eq!(document.scroll_offset(s), Some((0.0, 0.0)));
    assert_eq!(log(&mut document), ["pointerdown #s", "pointerup #s"]);
    // Other buttons do not press the scrollbar.
    let button = Button::Secondary;
    let (x, y) = (192.0, 180.0);
    handle(
        &mut document,
        Input::PointerDown {
            x,
            y,
            button,
            clicks: 1,
        },
    );
    handle(&mut document, Input::PointerUp { x, y, button });
    document.paint();
    assert_eq!(document.scroll_offset(s), Some((0.0, 0.0)));
}

/// How many fills of `color` the display list holds.
fn fills(document: &Document, color: [u8; 4]) -> usize {
    let fill = |item: &&Item| matches!(item, Item::Fill { color: own, .. } if *own == color);
    document.display_list().items.iter().filter(fill).count()
}

#[test]
fn part_hover_and_active_styles_apply_to_the_part_under_the_pointer_and_the_one_held() {
    let css = format!("{BAR_CSS} {STYLED_CSS}");
    let (mut document, s) = bar_document(&css);
    let thumb = |document: &Document| [10, 20, 30].map(|red| fills(document, [red, 0, 0, 255]));
    assert_eq!(thumb(&document), [1, 0, 0]);
    move_to(&mut document, 100.0, 30.0);
    document.paint();
    assert_eq!(thumb(&document), [1, 0, 0], "over the content");
    move_to(&mut document, 192.0, 30.0);
    document.paint();
    assert_eq!(thumb(&document), [0, 1, 0], "hovered");
    down(&mut document, 192.0, 30.0, 1);
    document.paint();
    assert_eq!(thumb(&document), [0, 0, 1], "held");
    move_to(&mut document, 100.0, 100.0);
    document.paint();
    assert_eq!(thumb(&document), [0, 0, 1], "still held off the thumb");
    assert_eq!(
        dump::display_list(&document),
        dump::display_list(&fresh(&document, &css))
    );
    up(&mut document, 100.0, 100.0);
    document.paint();
    assert_eq!(thumb(&document), [1, 0, 0], "released away");
    assert_eq!(fills(&document, [0, 0, 40, 255]), 0);
    down(&mut document, 192.0, 190.0, 1);
    document.paint();
    assert_eq!(fills(&document, [0, 0, 40, 255]), 1, "the track held");
    handle(&mut document, Input::Blur);
    document.paint();
    assert_eq!(document.scrollbar_part(s), ScrollbarPart::default());
    assert_eq!(fills(&document, [0, 0, 40, 255]), 0);
}

#[test]
fn the_viewports_thumb_drags_and_its_track_pages_with_part_states_styled_on_html_or_body() {
    for element in ["html", "body"] {
        // 300 px of 1500 show: the thumb is 60 px long and travels 240 px.
        let css = format!(
            "html {{ overflow: auto }} body {{ margin: 0 }} #tall {{ height: 1500px }} {}",
            STYLED_CSS.replace("#s", element)
        );
        let mut document = new_document(&css, "<div id=\"tall\"></div>", VIEWPORT);
        document.paint();
        let html = document.scroller().unwrap();
        let thumb = |document: &Document| [10, 20, 30].map(|red| fills(document, [red, 0, 0, 255]));
        assert_eq!(thumb(&document), [1, 0, 0], "{element}");
        move_to(&mut document, 392.0, 30.0);
        document.paint();
        assert_eq!(thumb(&document), [0, 1, 0], "{element} hovered");
        down(&mut document, 392.0, 30.0, 1);
        move_to(&mut document, 392.0, 90.0);
        document.paint();
        assert_eq!(
            document.scroll_offset(html),
            Some((0.0, 300.0)),
            "{element}"
        );
        assert_eq!(thumb(&document), [0, 0, 1], "{element} held");
        assert_eq!(
            dump::display_list(&document),
            dump::display_list(&fresh(&document, &css)),
            "{element}"
        );
        up(&mut document, 392.0, 90.0);
        // The thumb is at 60..120 now: a press below it pages down.
        down(&mut document, 392.0, 250.0, 1);
        document.paint();
        assert_eq!(
            document.scroll_offset(html),
            Some((0.0, 562.0)),
            "{element}"
        );
        assert_eq!(fills(&document, [0, 0, 40, 255]), 1, "{element} track held");
        up(&mut document, 392.0, 250.0);
        document.paint();
        assert_eq!(document.scrollbar_part(html).active, None, "{element}");
    }
}

#[test]
fn a_minimum_thumb_over_a_million_px_drags_to_both_ends_exactly_and_the_corner_scrolls_nothing() {
    let css = "body { margin: 0 } \
        #s { position: absolute; left: 0; top: 0; width: 200px; height: 200px; overflow: scroll } \
        #s div { width: 1000000px; height: 1000000px }";
    let (mut document, s) = bar_document(css);
    let (across, down_range) = document.scroll_range(s).unwrap();
    assert!(across > 999_000.0 && down_range > 999_000.0);
    // The vertical thumb is at its minimum, 17 px, at the top of the track.
    move_to(&mut document, 192.0, 16.0);
    assert_eq!(document.scrollbar_part(s).hover, Some(THUMB));
    move_to(&mut document, 192.0, 18.0);
    assert_ne!(document.scrollbar_part(s).hover, Some(THUMB));
    down(&mut document, 192.0, 5.0, 1);
    for (y, expected) in [(400.0, down_range), (-400.0, 0.0), (5000.0, down_range)] {
        move_to(&mut document, 192.0, y);
        assert_eq!(document.scroll_offset(s), Some((0.0, expected)), "at {y}");
    }
    up(&mut document, 192.0, 5000.0);
    // The horizontal thumb, at the far end of its track now, drags back.
    let horizontal = ScrollbarHit::Thumb {
        axis: Axis::Horizontal,
    };
    down(&mut document, 5.0, 192.0, 1);
    assert_eq!(document.scrollbar_part(s).active, Some(horizontal));
    move_to(&mut document, f32::MAX, 192.0);
    assert_eq!(document.scroll_offset(s), Some((across, down_range)));
    up(&mut document, 0.0, 192.0);
    // The corner where both bars meet scrolls nothing and pages nothing.
    let before = document.scroll_offset(s);
    move_to(&mut document, 192.0, 192.0);
    assert_eq!(document.scrollbar_part(s).hover, Some(ScrollbarHit::Corner));
    down(&mut document, 192.0, 192.0, 1);
    move_to(&mut document, 100.0, 100.0);
    up(&mut document, 100.0, 100.0);
    assert_eq!(document.scroll_offset(s), before);
    assert_eq!(document.scrollbar_part(s), ScrollbarPart::default());
    frame(&mut document);
    document.paint();
    assert_eq!(
        dump::display_list(&document),
        dump::display_list(&fresh(&document, css))
    );
}

#[test]
fn bars_larger_than_their_box_or_of_no_size_take_no_drag_and_presses_reach_the_content() {
    let css = "body { margin: 0 } div { position: absolute } \
        #t { left: 0; top: 0; width: 12px; height: 12px; overflow: scroll } \
        #z { left: 100px; top: 0; width: 60px; height: 60px; overflow: auto } \
        #z::-webkit-scrollbar { width: 0; height: 0 } \
        #t > div, #z > div { position: static; width: 300px; height: 300px }";
    let mut document = new_document(
        css,
        "<div id=\"t\"><div id=\"tc\"></div></div><div id=\"z\"><div id=\"zc\"></div></div>",
        VIEWPORT,
    );
    document.paint();
    let (t, z) = (id(&document, "t"), id(&document, "z"));
    // Presses and drags everywhere over and around the tiny box, all of
    // which is the corner of its bars.
    for x in 0..20 {
        for y in 0..20 {
            let (x, y) = (x as f32, y as f32);
            down(&mut document, x, y, 1);
            move_to(&mut document, x + 37.0, y + 41.0);
            assert_eq!(document.scrollbar_part(t).active, None);
            up(&mut document, x + 37.0, y + 41.0);
            assert_eq!(document.scroll_offset(t), Some((0.0, 0.0)));
        }
    }
    // No-size bars: a press at the right edge goes to the content.
    log(&mut document);
    down(&mut document, 159.0, 30.0, 1);
    up(&mut document, 159.0, 30.0);
    assert_eq!(
        log(&mut document)
            .into_iter()
            .filter(|event| !event.starts_with("pointerenter"))
            .collect::<Vec<_>>(),
        [
            "pointerout html",
            "pointerover #zc",
            "pointerdown #zc",
            "pointerup #zc",
            "click #zc"
        ]
    );
    assert_eq!(document.scrollbar_part(z), ScrollbarPart::default());
    // The wheel still scrolls both.
    for (x, scroller) in [(5.0, t), (130.0, z)] {
        handle(
            &mut document,
            Input::Wheel {
                x,
                y: 5.0,
                dx: 0.0,
                dy: 40.0,
            },
        );
        assert!(document.scroll_offset(scroller).unwrap().1 > 0.0);
    }
    frame(&mut document);
    document.paint();
    assert_eq!(
        dump::display_list(&document),
        dump::display_list(&fresh(&document, css))
    );
}
