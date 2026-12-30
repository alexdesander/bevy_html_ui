//! Animations in documents: what they cost, their events, and how they follow
//! media queries, new sheets and `!important`.

use super::{NoSources, VIEWPORT, at, motion_events, number, width};
use crate::{
    EventKind, Formatters, Viewport,
    css::{PropertyId, PropertyValue, PseudoElement, values::Color},
    test_support::{LayOut, bound_source, new_document, sheet},
};

#[test]
fn an_animation_runs_on_the_clock_its_owner_gives_and_nowhere_else() {
    let mut document = new_document(
        "@keyframes fade { from { opacity: 0 } to { opacity: 1 } } \
         #a { width: 10px; height: 10px; animation: fade 1s linear }",
        "<div id=\"a\"></div>",
        VIEWPORT,
    );
    document.paint();
    assert_eq!(number(&document, "a", PropertyId::Opacity), 0.0);
    assert!(document.is_animating());
    document.paint();
    assert_eq!(number(&document, "a", PropertyId::Opacity), 0.0);
    at(&mut document, 250);
    document.paint();
    assert_eq!(number(&document, "a", PropertyId::Opacity), 0.25);
    // A clock that goes back counts as the last one.
    at(&mut document, 100);
    document.paint();
    assert_eq!(number(&document, "a", PropertyId::Opacity), 0.25);
    at(&mut document, 1000);
    document.paint();
    assert_eq!(number(&document, "a", PropertyId::Opacity), 1.0);
    assert_eq!(
        motion_events(&mut document),
        ["animationstart a fade 0", "animationend a fade 1"]
    );
    assert!(!document.is_animating());
}

#[test]
fn a_document_whose_animations_ended_does_no_work_at_later_times() {
    let mut document = new_document(
        "@keyframes grow { from { width: 0 } to { width: 100px } } \
         div { height: 5px } #a { animation: grow 200ms linear forwards } \
         #b { animation: grow 100ms 2 alternate }",
        "<div id=\"a\"></div><div id=\"b\"></div><p>text</p>",
        VIEWPORT,
    );
    document.paint();
    at(&mut document, 500);
    document.paint();
    motion_events(&mut document);
    assert!(!document.is_animating());
    let done = *document.work();
    for ms in [600, 10_000, 3_600_000] {
        at(&mut document, ms);
        document.paint();
        assert_eq!(*document.work(), done);
    }
    assert_eq!(width(&document, "a"), 100.0);
}

#[test]
fn animated_frames_sample_only_the_elements_with_motion_without_the_cascade() {
    let mut document = new_document(
        "@keyframes spin { to { transform: rotate(360deg) } } \
         div { width: 5px; height: 5px } #a { animation: spin 1s linear infinite }",
        &"<div></div>"
            .repeat(50)
            .replacen("<div></div>", "<div id=\"a\"></div>", 1),
        VIEWPORT,
    );
    document.paint();
    let before = *document.work();
    at(&mut document, 100);
    document.paint();
    let done = *document.work() - before;
    assert_eq!(done.styled, 0);
    assert_eq!(done.animated, 1);
    assert_eq!(done.painted, 1);
}

#[test]
fn a_jump_of_hours_over_an_infinite_animation_takes_one_sample_and_one_iteration_event() {
    let mut document = new_document(
        "@keyframes grow { from { width: 0 } to { width: 100px } } \
         #a { height: 5px; animation: grow 400ms linear infinite }",
        "<div id=\"a\"></div>",
        VIEWPORT,
    );
    document.paint();
    motion_events(&mut document);
    let before = *document.work();
    at(&mut document, 5 * 3_600_000 + 100);
    document.paint();
    assert_eq!((*document.work() - before).animated, 1);
    assert_eq!(width(&document, "a"), 25.0);
    assert_eq!(
        motion_events(&mut document),
        ["animationiteration a grow 18000"]
    );
}

#[test]
fn before_and_after_pseudo_elements_animate_with_their_events() {
    let mut document = new_document(
        "@keyframes fade { from { opacity: 0 } to { opacity: 1 } } \
         #a::before { content: \"\"; display: block; height: 2px; animation: fade 1s linear } \
         #a::after { content: \"x\"; animation: fade 2s linear }",
        "<div id=\"a\"></div>",
        VIEWPORT,
    );
    document.paint();
    at(&mut document, 500);
    document.paint();
    let node = document.dom().element_by_id("a").unwrap();
    let opacity = |pseudo| match document
        .pseudo_style(node, pseudo)
        .unwrap()
        .get(&PropertyId::Opacity)
    {
        PropertyValue::Number(value) => value,
        other => panic!("{other:?}"),
    };
    assert_eq!(opacity(PseudoElement::Before), 0.5);
    assert_eq!(opacity(PseudoElement::After), 0.25);
    assert_eq!(
        motion_events(&mut document),
        [
            "animationstart a::before fade 0",
            "animationstart a::after fade 0"
        ]
    );
}

#[test]
fn scrollbar_parts_do_not_animate() {
    let mut document = new_document(
        "@keyframes tint { from { background-color: red } to { background-color: blue } } \
         #s { overflow: scroll; width: 50px; height: 50px } \
         #s::-webkit-scrollbar { width: 8px } \
         #s::-webkit-scrollbar-thumb { background-color: lime; animation: tint 1s linear }",
        "<div id=\"s\"><div style=\"height: 200px\"></div></div>",
        VIEWPORT,
    );
    document.paint();
    at(&mut document, 500);
    document.paint();
    let node = document.dom().element_by_id("s").unwrap();
    let thumb = document
        .pseudo_style(node, PseudoElement::ScrollbarThumb)
        .unwrap();
    assert_eq!(
        thumb.background_color,
        Color::Rgba {
            r: 0,
            g: 255,
            b: 0,
            a: 255
        }
    );
    assert!(!document.is_animating());
    assert!(motion_events(&mut document).is_empty());
}

#[test]
fn keyframes_follow_media_queries_and_new_sheets_keep_running_animations() {
    let css = "@keyframes grow { from { width: 0 } to { width: 100px } } \
         @media (max-width: 200px) { @keyframes grow { from { width: 0 } to { width: 10px } } } \
         #a { height: 5px; animation: grow 1s linear }";
    let mut document = new_document(css, "<div id=\"a\"></div>", VIEWPORT);
    document.paint();
    at(&mut document, 500);
    document.paint();
    assert_eq!(width(&document, "a"), 50.0);
    document.set_viewport(Viewport {
        width: 150.0,
        ..VIEWPORT
    });
    document.paint();
    assert_eq!(width(&document, "a"), 5.0);
    // A hot reload: the same name and timing keep their time.
    document.set_sheets(vec![sheet(&css.replace("10px", "20px"))]);
    at(&mut document, 600);
    document.paint();
    assert_eq!(width(&document, "a"), 12.0);
    assert_eq!(motion_events(&mut document), ["animationstart a grow 0"]);
}

#[test]
fn important_declarations_win_over_animations_and_animated_values_reach_children() {
    let mut document = new_document(
        "@keyframes all { from { width: 0; font-size: 10px } to { width: 100px; font-size: 30px } } \
         #a { height: 5px; width: 7px !important; animation: all 1s linear } \
         #c { width: 2em; height: 1px }",
        "<div id=\"a\"><div id=\"c\"></div></div>",
        VIEWPORT,
    );
    document.paint();
    at(&mut document, 500);
    document.paint();
    assert_eq!(width(&document, "a"), 7.0);
    assert_eq!(width(&document, "c"), 40.0);
}

#[test]
fn animation_events_send_their_markup_actions() {
    let mut document = bound_source(
        "<!DOCTYPE html><html><head></head><body>\
         <div id=\"a\" data-on-animationend=\"done\"><div id=\"b\"></div></div></body></html>",
    );
    document.set_sheets(vec![sheet(
        "@keyframes fade { to { opacity: 0 } } #b { animation: fade 100ms }",
    )]);
    document.set_viewport(VIEWPORT);
    document.update_bindings(&NoSources, &Formatters::new());
    document.paint();
    at(&mut document, 200);
    document.paint();
    document.update_bindings(&NoSources, &Formatters::new());
    let actions = document.take_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].name, "done");
    assert_eq!(actions[0].kind, EventKind::AnimationEnd);
    let motion = actions[0].event.motion.as_ref().unwrap();
    assert_eq!((motion.name.as_str(), motion.elapsed), ("fade", 0.1));
}

#[test]
fn control_parts_animate_and_those_in_chromiums_shadow_trees_send_no_events() {
    let mut document = new_document(
        "@keyframes tint { to { background-color: rgb(0, 0, 200) } } \
         progress { appearance: none } \
         progress::-webkit-progress-bar { background-color: rgb(0, 0, 0); animation: tint 1s linear } \
         select { appearance: base-select } \
         select::picker-icon { background-color: rgb(0, 0, 0); transition: background-color 1s linear } \
         select.on::picker-icon { background-color: rgb(200, 0, 0) }",
        "<progress id=\"p\" value=\"0.5\"></progress><select id=\"s\"><option>a</option></select>",
        VIEWPORT,
    );
    document.paint();
    let (p, s) = (
        document.dom().element_by_id("p").unwrap(),
        document.dom().element_by_id("s").unwrap(),
    );
    document.dom_mut().add_class(s, "on").unwrap();
    document.paint();
    at(&mut document, 500);
    document.paint();
    assert!(document.is_animating());
    let bar = document
        .pseudo_style(p, PseudoElement::ProgressBar)
        .unwrap();
    let icon = document.pseudo_style(s, PseudoElement::PickerIcon).unwrap();
    let rgb = |r, g, b| Color::Rgba { r, g, b, a: 255 };
    assert_eq!(bar.background_color, rgb(0, 0, 100));
    assert_eq!(icon.background_color, rgb(100, 0, 0));
    assert_eq!(
        motion_events(&mut document),
        [
            "transitionrun s::picker-icon background-color 0",
            "transitionstart s::picker-icon background-color 0"
        ]
    );
}

#[test]
fn a_selection_takes_no_transition() {
    let mut document = new_document(
        "input::selection { background-color: rgb(0, 0, 0); transition: background-color 1s linear } \
         input.on::selection { background-color: rgb(200, 0, 0) }",
        "<input id=\"i\" value=\"text\">",
        VIEWPORT,
    );
    document.paint();
    let node = document.dom().element_by_id("i").unwrap();
    document.dom_mut().add_class(node, "on").unwrap();
    at(&mut document, 500);
    document.paint();
    let selection = document
        .pseudo_style(node, PseudoElement::Selection)
        .unwrap();
    let red = Color::Rgba {
        r: 200,
        g: 0,
        b: 0,
        a: 255,
    };
    assert_eq!(selection.background_color, red);
    assert!(!document.is_animating());
}
