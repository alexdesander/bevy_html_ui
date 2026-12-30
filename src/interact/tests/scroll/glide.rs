//! Smooth scrolling.

use std::time::Duration;

use super::*;
use crate::Clock;

fn y_of(document: &Document, node: NodeId) -> f32 {
    document.scroll_offset(node).unwrap().1
}

/// The offsets of `node` at each of `times`, in ms, checking that they
/// never move back.
fn glide_offsets(document: &mut Document, node: NodeId, times: &[u64]) -> Vec<f32> {
    let offsets: Vec<f32> = times
        .iter()
        .map(|&ms| {
            at_ms(document, ms);
            y_of(document, node)
        })
        .collect();
    assert!(
        offsets.windows(2).all(|pair| pair[1] >= pair[0]),
        "{offsets:?}"
    );
    offsets
}

fn smooth_bar_document(css: &str) -> (Document, NodeId) {
    let (mut document, s) = bar_document(css);
    document.set_smooth_scrolling(true);
    (document, s)
}

const WHEEL: Input = Input::Wheel {
    x: 50.0,
    y: 50.0,
    dx: 0.0,
    dy: 120.0,
};

#[test]
fn user_scrolls_are_instant_by_default() {
    let (mut document, s) = bar_document(BAR_CSS);
    handle(&mut document, WHEEL);
    document.paint();
    assert_eq!(y_of(&document, s), 120.0);
    assert!(!document.is_animating());
}

#[test]
fn a_wheel_step_glides_monotonically_on_the_real_clock_and_reaches_its_target_after_150_ms() {
    let (mut document, s) = smooth_bar_document(BAR_CSS);
    handle(&mut document, WHEEL);
    document.paint();
    assert_eq!(y_of(&document, s), 0.0, "nothing moves before time passes");
    assert!(document.is_animating());
    // The scene clock does not drive glides.
    document.set_clock(Clock {
        scene: Duration::from_secs(5),
        real: Duration::ZERO,
    });
    document.paint();
    assert_eq!(y_of(&document, s), 0.0);
    let offsets = glide_offsets(&mut document, s, &[16, 32, 64, 100, 149, 150, 400]);
    assert!(offsets[0] > 0.0 && offsets[4] < 120.0, "{offsets:?}");
    // Ease-out: the first sixteenth of the time covers more than a
    // sixteenth of the way.
    assert!(offsets[0] > 120.0 * 16.0 / 150.0, "{offsets:?}");
    assert_eq!(&offsets[5..], [120.0, 120.0]);
    assert!(!document.is_animating());
}

#[test]
fn a_second_wheel_step_mid_glide_goes_on_from_where_it_is_to_the_sum_of_both() {
    let (mut document, s) = smooth_bar_document(BAR_CSS);
    handle(&mut document, WHEEL);
    at_ms(&mut document, 50);
    let mid = y_of(&document, s);
    assert!(mid > 0.0 && mid < 120.0);
    handle(&mut document, WHEEL);
    document.paint();
    assert_eq!(y_of(&document, s), mid, "a retarget does not jump");
    let offsets = glide_offsets(&mut document, s, &[60, 100, 150, 199, 400, 500]);
    assert!(offsets[3] < 240.0, "{offsets:?}");
    assert_eq!(&offsets[4..], [240.0, 240.0]);
    // A step back while gliding forward turns around from where it is.
    handle(&mut document, WHEEL);
    at_ms(&mut document, 550);
    let back = y_of(&document, s);
    assert!(back > 240.0 && back < 360.0, "{back}");
    let (x, y) = (50.0, 50.0);
    handle(
        &mut document,
        Input::Wheel {
            x,
            y,
            dx: 0.0,
            dy: -400.0,
        },
    );
    at_ms(&mut document, 560);
    assert!(y_of(&document, s) < back);
    at_ms(&mut document, 2000);
    assert_eq!(y_of(&document, s), 0.0, "360 less 400, clamped");
}

/// The viewport scrolls 2,700 px; a focusable box sits at 2,000 px.
fn tall_document() -> (Document, NodeId, NodeId) {
    let mut document = new_document(
        "html { overflow: auto } body { margin: 0; height: 3000px } \
         #f { position: absolute; top: 2000px; width: 50px; height: 50px }",
        "<div id=\"f\" tabindex=\"0\"></div>",
        VIEWPORT,
    );
    document.paint();
    let html = document.scroller().unwrap();
    let f = id(&document, "f");
    (document, html, f)
}

#[test]
fn page_down_home_and_end_glide_to_where_they_scroll_at_once() {
    let (mut instant, root, _) = tall_document();
    let (mut document, html, _) = tall_document();
    document.set_smooth_scrolling(true);
    let mut ms = 0;
    for pressed in [Key::PageDown, Key::End, Key::Home] {
        handle(&mut instant, key(pressed.clone(), Modifiers::default()));
        instant.paint();
        let target = y_of(&instant, root);
        at_ms(&mut document, ms);
        let before = y_of(&document, html);
        handle(&mut document, key(pressed.clone(), Modifiers::default()));
        let offsets: Vec<f32> = [0, 20, 100, 300]
            .iter()
            .map(|step| {
                at_ms(&mut document, ms + step);
                y_of(&document, html)
            })
            .collect();
        assert_eq!(offsets[0], before, "{pressed:?}");
        assert!(
            offsets[1] != before && offsets[2] != target,
            "{pressed:?}: {offsets:?}"
        );
        assert_eq!(offsets[3], target, "{pressed:?}");
        ms += 1000;
    }
}

#[test]
fn a_track_press_glides_a_page_and_a_thumb_drag_stays_immediate() {
    let (mut document, s) = smooth_bar_document(BAR_CSS);
    down(&mut document, 192.0, 180.0, 1);
    up(&mut document, 192.0, 180.0);
    document.paint();
    assert_eq!(y_of(&document, s), 0.0);
    let offsets = glide_offsets(&mut document, s, &[20, 100, 300]);
    assert!(offsets[0] > 0.0 && offsets[1] < 175.0, "{offsets:?}");
    assert_eq!(offsets[2], 175.0);
    // The thumb, at 35..75, grabbed 10 px in and moved 50 px down.
    move_to(&mut document, 192.0, 45.0);
    down(&mut document, 192.0, 45.0, 1);
    move_to(&mut document, 192.0, 95.0);
    document.paint();
    assert_eq!(y_of(&document, s), 425.0);
    assert!(!document.is_animating());
}

#[test]
fn a_thumb_press_stops_a_glide_where_it_is() {
    let (mut document, s) = smooth_bar_document(BAR_CSS);
    handle(&mut document, WHEEL);
    at_ms(&mut document, 50);
    let mid = y_of(&document, s);
    // The thumb is at about 17..57.
    move_to(&mut document, 192.0, 35.0);
    down(&mut document, 192.0, 35.0, 1);
    assert!(!document.is_animating());
    at_ms(&mut document, 500);
    assert_eq!(y_of(&document, s), mid);
}

#[test]
fn focus_moved_by_navigation_glides_its_element_into_view() {
    let (mut instant, root, _) = tall_document();
    handle(&mut instant, Input::Navigate(Nav::Next));
    instant.paint();
    let target = y_of(&instant, root);
    assert!(target > 1000.0, "{target}");
    let (mut document, html, f) = tall_document();
    document.set_smooth_scrolling(true);
    handle(&mut document, Input::Navigate(Nav::Next));
    assert_eq!(document.focused(), Some(f));
    let offsets = glide_offsets(&mut document, html, &[0, 30, 150, 299, 300]);
    assert_eq!(offsets[0], 0.0);
    assert!(offsets[1] > 0.0 && offsets[3] < target, "{offsets:?}");
    assert_eq!(offsets[4], target);
}

#[test]
fn rust_scrolls_follow_scroll_behavior_with_auto_and_the_behavior_they_are_given_otherwise() {
    let smooth_css = format!("{BAR_CSS} #s {{ scroll-behavior: smooth }}");
    for (css, behavior, glides) in [
        (BAR_CSS.to_owned(), ScrollBehavior::Auto, false),
        (smooth_css.clone(), ScrollBehavior::Auto, true),
        (smooth_css.clone(), ScrollBehavior::Instant, false),
        (BAR_CSS.to_owned(), ScrollBehavior::Smooth, true),
    ] {
        let at = format!("{behavior:?} {css}");
        // The switch for user scrolls plays no part.
        let (mut document, s) = bar_document(&css);
        document.scroll_to_with(s, 0.0, 400.0, behavior);
        document.paint();
        assert_eq!(y_of(&document, s) == 0.0, glides, "{at}");
        assert_eq!(document.is_animating(), glides, "{at}");
        at_ms(&mut document, 300);
        assert_eq!(y_of(&document, s), 400.0, "{at}");
        // `scroll_by` and `scroll_into_view` take it alike.
        document.scroll_by_with(s, f32::NAN, -100.0, behavior);
        document.paint();
        assert_eq!(y_of(&document, s) == 400.0, glides, "{at}");
        at_ms(&mut document, 600);
        assert_eq!(y_of(&document, s), 300.0, "{at}");
    }
    // The plain calls mean `Auto`.
    let (mut document, s) = bar_document(&smooth_css);
    document.scroll_by(s, 0.0, 50.0);
    document.paint();
    assert_eq!(y_of(&document, s), 0.0);
    assert!(document.is_animating());
    // An instant scroll stops the glide.
    at_ms(&mut document, 20);
    document.scroll_to_with(s, f32::NAN, 10.0, ScrollBehavior::Instant);
    at_ms(&mut document, 500);
    assert_eq!(y_of(&document, s), 10.0);
    assert!(!document.is_animating());
}

#[test]
fn scroll_into_view_with_smooth_glides_every_container_of_the_chain() {
    let css = "html { overflow: auto } body { margin: 0; height: 3000px } \
        #s { position: absolute; top: 1000px; width: 200px; height: 200px; overflow: auto } \
        #s div { height: 1000px } #t { height: 10px !important }";
    let body = "<div id=\"s\"><div></div><div id=\"t\"></div></div>";
    let mut instant = new_document(css, body, VIEWPORT);
    instant.paint();
    let ids = |document: &Document| {
        let scroller = document.scroller().unwrap();
        (scroller, id(document, "s"), id(document, "t"))
    };
    let (root, inner, t) = ids(&instant);
    instant.scroll_into_view_with(t, ScrollBehavior::Instant);
    instant.paint();
    let mut document = new_document(css, body, VIEWPORT);
    document.paint();
    let (html, s, t) = ids(&document);
    document.scroll_into_view_with(t, ScrollBehavior::Smooth);
    document.paint();
    assert_eq!(y_of(&document, s), 0.0);
    assert_eq!(y_of(&document, html), 0.0);
    at_ms(&mut document, 300);
    assert_eq!(y_of(&document, s), y_of(&instant, inner));
    assert_eq!(y_of(&document, html), y_of(&instant, root));
    assert!(y_of(&document, s) > 0.0 && y_of(&document, html) > 0.0);
}

#[test]
fn a_glide_sends_scroll_on_the_frames_that_move_alone_and_does_no_style_layout_or_item_work() {
    let (mut document, s) = smooth_bar_document(BAR_CSS);
    frame(&mut document);
    log(&mut document);
    handle(&mut document, WHEEL);
    frame(&mut document);
    assert!(log(&mut document).iter().all(|event| event != "scroll #s"));
    let work = *document.work();
    let (mut frames, mut last) = (0, 0);
    for ms in [10, 10, 20, 20, 30, 80, 149, 150, 150, 200, 300] {
        document.set_clock(Clock {
            scene: Duration::ZERO,
            real: Duration::from_millis(ms),
        });
        let before = y_of(&document, s);
        frame(&mut document);
        let moved = y_of(&document, s) != before;
        frames += u64::from(moved);
        let scrolls = log(&mut document)
            .iter()
            .filter(|event| *event == "scroll #s")
            .count();
        assert_eq!(scrolls, usize::from(moved), "at {ms} ms");
        // It moves when time passed while it was short of its target.
        assert_eq!(moved, ms > last && before < 120.0, "at {ms} ms: {before}");
        last = ms;
    }
    assert_eq!(frames, 6);
    let done = *document.work() - work;
    assert_eq!(
        (
            done.styled,
            done.boxed,
            done.laid_out,
            done.painted,
            done.animated,
            done.scrolled
        ),
        (0, 0, 0, 0, 0, frames)
    );
}

#[test]
fn a_glide_sampled_in_many_small_steps_equals_one_sampled_once() {
    let (mut stepped, s) = smooth_bar_document(BAR_CSS);
    let (mut once, t) = smooth_bar_document(BAR_CSS);
    for document in [&mut stepped, &mut once] {
        handle(document, WHEEL);
        handle(document, key(Key::PageDown, Modifiers::default()));
    }
    for ms in 1..=97 {
        at_ms(&mut stepped, ms);
    }
    at_ms(&mut once, 97);
    assert_eq!(stepped.scroll_offset(s), once.scroll_offset(t));
    assert_eq!(dump::display_list(&stepped), dump::display_list(&once));
}

/// Sets the real clock to `ms` and runs a frame; the `scroll` events of `#s`.
fn scrolls_at_ms(document: &mut Document, ms: u64) -> usize {
    document.set_clock(Clock {
        scene: Duration::ZERO,
        real: Duration::from_millis(ms),
    });
    frame(document);
    log(document)
        .iter()
        .filter(|event| *event == "scroll #s")
        .count()
}

#[test]
fn a_glide_to_where_the_container_is_starts_nothing_and_one_mid_glide_stops_it_there() {
    let (mut document, s) = bar_document(BAR_CSS);
    frame(&mut document);
    log(&mut document);
    document.scroll_to_with(s, 0.0, 0.0, ScrollBehavior::Smooth);
    assert!(!document.is_animating());
    assert_eq!(scrolls_at_ms(&mut document, 100), 0);
    document.scroll_to_with(s, 0.0, 400.0, ScrollBehavior::Smooth);
    assert_eq!(scrolls_at_ms(&mut document, 150), 1);
    let mid = y_of(&document, s);
    assert!(mid > 0.0 && mid < 400.0, "{mid}");
    document.scroll_by_with(s, 0.0, mid - 400.0, ScrollBehavior::Smooth);
    assert!(!document.is_animating());
    assert_eq!(scrolls_at_ms(&mut document, 1000), 0);
    assert_eq!(y_of(&document, s), mid);
}

#[test]
fn a_glide_whose_range_shrinks_stops_at_the_new_end_and_a_step_back_goes_back_from_there() {
    let (mut document, s) = smooth_bar_document(BAR_CSS);
    document.scroll_to_with(s, 0.0, 800.0, ScrollBehavior::Smooth);
    at_ms(&mut document, 50);
    assert!(y_of(&document, s) > 200.0);
    let content = document.dom().first_child(s).unwrap();
    document
        .dom_mut()
        .set_style_property(content, "height", "400px")
        .unwrap();
    at_ms(&mut document, 60);
    assert_eq!(y_of(&document, s), 200.0);
    assert!(document.is_animating());
    handle(
        &mut document,
        Input::Wheel {
            x: 50.0,
            y: 50.0,
            dx: 0.0,
            dy: -40.0,
        },
    );
    at_ms(&mut document, 1000);
    assert_eq!(y_of(&document, s), 160.0);
    assert!(!document.is_animating());
}

#[test]
fn a_glide_of_a_container_removed_or_hidden_ends_with_no_scroll_event() {
    for remove in [true, false] {
        let (mut document, s) = bar_document(BAR_CSS);
        frame(&mut document);
        log(&mut document);
        document.scroll_to_with(s, 0.0, 400.0, ScrollBehavior::Smooth);
        assert_eq!(scrolls_at_ms(&mut document, 50), 1);
        match remove {
            true => document.dom_mut().remove(s),
            false => document
                .dom_mut()
                .set_style_property(s, "display", "none")
                .unwrap(),
        }
        assert_eq!(scrolls_at_ms(&mut document, 60), 0, "removed: {remove}");
        assert!(!document.is_animating(), "removed: {remove}");
        if !remove {
            document
                .dom_mut()
                .remove_style_property(s, "display")
                .unwrap();
            assert_eq!(scrolls_at_ms(&mut document, 1000), 0);
            assert_eq!(y_of(&document, s), 0.0);
        }
    }
}

#[test]
fn a_glide_goes_on_when_scroll_behavior_changes_and_the_new_value_rules_the_next_auto_scroll() {
    let (mut document, s) = bar_document(&format!("{BAR_CSS} #s {{ scroll-behavior: smooth }}"));
    document.scroll_to(s, 0.0, 400.0);
    at_ms(&mut document, 50);
    let mid = y_of(&document, s);
    document
        .dom_mut()
        .set_style_property(s, "scroll-behavior", "auto")
        .unwrap();
    at_ms(&mut document, 100);
    assert!(y_of(&document, s) > mid && y_of(&document, s) < 400.0);
    at_ms(&mut document, 400);
    assert_eq!(y_of(&document, s), 400.0);
    document.scroll_to(s, 0.0, 0.0);
    assert!(!document.is_animating());
    document.paint();
    assert_eq!(y_of(&document, s), 0.0);
}

#[test]
fn a_far_jump_of_the_real_clock_ends_a_glide_in_one_frame() {
    let (mut document, s) = bar_document(BAR_CSS);
    document.scroll_to_with(s, 0.0, 400.0, ScrollBehavior::Smooth);
    document.set_clock(Clock {
        scene: Duration::ZERO,
        real: Duration::MAX,
    });
    document.paint();
    assert_eq!(y_of(&document, s), 400.0);
    assert!(!document.is_animating());
}

#[test]
fn an_arrow_step_that_jumps_a_gliding_container_to_its_end_leaves_the_one_around_it() {
    let css = "html { overflow: auto } body { margin: 0; height: 3000px } \
        #s { width: 200px; height: 200px; overflow: auto; scroll-behavior: smooth } \
        #s div { height: 1000px }";
    let body = "<div id=\"s\" tabindex=\"0\"><div></div></div>";
    let mut document = new_document(css, body, VIEWPORT);
    document.paint();
    let (html, s) = (document.scroller().unwrap(), id(&document, "s"));
    document.focus(s);
    document.scroll_to(s, 0.0, 800.0);
    at_ms(&mut document, 200);
    let near = y_of(&document, s);
    assert!(near > 760.0 && near < 800.0, "{near}");
    // User scrolls are instant: the step jumps from where it is.
    handle(&mut document, Input::Navigate(Nav::Down));
    document.paint();
    assert_eq!(y_of(&document, s), 800.0);
    assert_eq!(y_of(&document, html), 0.0);
}
