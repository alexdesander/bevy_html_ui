//! Transitions in documents: elements that come and go through bindings, what
//! starts no transition, and markup actions. Random changes follow a simple
//! model of the transition rules.

use std::time::Duration;

use bevy_reflect::PartialReflect;

use super::{VIEWPORT, at};
use crate::{
    Clock, Document, EventKind, Formatters, Sources,
    css::{PropertyId, PropertyValue, values::Display},
    test_support::{LayOut, Random, bound_source, new_document, sheet},
};

/// One boolean source, `open`.
struct Open {
    open: bool,
    revision: u64,
}

impl Sources for Open {
    fn revision(&self, name: &str) -> Option<u64> {
        (name == "open").then_some(self.revision)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        (name == "open").then_some(&self.open as &dyn PartialReflect)
    }
}

impl Open {
    fn set(&mut self, open: bool) {
        self.open = open;
        self.revision += 1;
    }
}

/// A frame: bindings, then styles and layout.
fn frame(document: &mut Document, sources: &Open) {
    document.update_bindings(sources, &Formatters::new());
    document.paint();
}

fn style_of<'d>(document: &'d Document, id: &str) -> Option<&'d crate::style::ComputedStyle> {
    let node = document.dom().element_by_id(id)?;
    document.style(node)
}

fn opacity(document: &Document, id: &str) -> f32 {
    match style_of(document, id).unwrap().get(&PropertyId::Opacity) {
        PropertyValue::Number(value) => value,
        other => panic!("{other:?}"),
    }
}

fn display(document: &Document, id: &str) -> Display {
    style_of(document, id).unwrap().display
}

/// The transition events taken from `document`, as `kind id property`.
fn transition_events(document: &mut Document) -> Vec<String> {
    document.update_bindings(
        &Open {
            open: false,
            revision: 0,
        },
        &Formatters::new(),
    );
    let events = document.take_events();
    let dom = document.dom();
    events
        .iter()
        .filter_map(|event| {
            let motion = event.info.motion.as_ref()?;
            Some(format!(
                "{} {} {}",
                event.kind.name(),
                dom.id(event.target).unwrap_or("?"),
                motion.name
            ))
        })
        .collect()
}

const PANEL: &str = "#panel { opacity: 1; transition: opacity 400ms linear, display 400ms allow-discrete } \
                     @starting-style { #panel { opacity: 0 } } \
                     #panel[hidden], #panel.gone { opacity: 0 }";

#[test]
fn a_data_show_panel_fades_in_from_its_starting_style_and_out_keeping_its_box_until_the_end() {
    let mut document = bound_source(
        "<!DOCTYPE html><html><head></head><body>\
         <div id=\"panel\" data-show=\"open\" data-class-gone=\"!open\">x</div></body></html>",
    );
    document.set_sheets(vec![sheet(PANEL)]);
    document.set_viewport(VIEWPORT);
    let mut sources = Open {
        open: false,
        revision: 1,
    };
    frame(&mut document, &sources);
    assert_eq!(display(&document, "panel"), Display::None);
    assert!(!document.is_animating());
    sources.set(true);
    at(&mut document, 1000);
    frame(&mut document, &sources);
    assert_eq!(display(&document, "panel"), Display::Block);
    assert_eq!(opacity(&document, "panel"), 0.0);
    at(&mut document, 1100);
    frame(&mut document, &sources);
    assert_eq!(opacity(&document, "panel"), 0.25);
    at(&mut document, 1400);
    frame(&mut document, &sources);
    assert_eq!(opacity(&document, "panel"), 1.0);
    transition_events(&mut document);
    sources.set(false);
    at(&mut document, 2000);
    frame(&mut document, &sources);
    // It keeps its box while it fades out.
    assert_eq!(display(&document, "panel"), Display::Block);
    assert_eq!(opacity(&document, "panel"), 1.0);
    at(&mut document, 2300);
    frame(&mut document, &sources);
    assert_eq!(display(&document, "panel"), Display::Block);
    assert_eq!(opacity(&document, "panel"), 0.25);
    assert!(document.is_animating());
    at(&mut document, 2400);
    frame(&mut document, &sources);
    assert_eq!(display(&document, "panel"), Display::None);
    assert_eq!(
        transition_events(&mut document),
        [
            "transitionrun panel display",
            "transitionstart panel display",
            "transitionrun panel opacity",
            "transitionstart panel opacity",
            "transitionend panel display",
            "transitionend panel opacity",
        ]
    );
    assert!(!document.is_animating());
}

#[test]
fn caret_and_accent_colors_that_follow_color_do_not_transition_with_it_but_set_ones_do() {
    let mut document = bound_source(
        "<!DOCTYPE html><html><head></head><body>\
         <input id=\"a\" data-class-on=\"open\"><input id=\"b\" data-class-on=\"open\"></body></html>",
    );
    document.set_sheets(vec![sheet(
        "input { transition: all 400ms linear; color: red; accent-color: currentcolor } \
         input.on { color: blue } #b { caret-color: red } #b.on { caret-color: blue }",
    )]);
    document.set_viewport(VIEWPORT);
    let mut sources = Open {
        open: false,
        revision: 1,
    };
    frame(&mut document, &sources);
    transition_events(&mut document);
    sources.set(true);
    at(&mut document, 1000);
    frame(&mut document, &sources);
    let mut events = transition_events(&mut document);
    events.retain(|event| event.starts_with("transitionrun"));
    assert_eq!(
        events,
        [
            "transitionrun a color",
            "transitionrun b caret-color",
            "transitionrun b color",
        ]
    );
}

#[test]
fn a_data_if_element_fades_in_when_inserted_and_goes_at_once_when_removed() {
    let mut document = bound_source(
        "<!DOCTYPE html><html><head></head><body>\
         <div id=\"panel\" data-if=\"open\">x</div></body></html>",
    );
    document.set_sheets(vec![sheet(PANEL)]);
    document.set_viewport(VIEWPORT);
    let mut sources = Open {
        open: false,
        revision: 1,
    };
    frame(&mut document, &sources);
    assert!(document.dom().element_by_id("panel").is_none());
    sources.set(true);
    at(&mut document, 500);
    frame(&mut document, &sources);
    assert_eq!(opacity(&document, "panel"), 0.0);
    at(&mut document, 700);
    frame(&mut document, &sources);
    assert_eq!(opacity(&document, "panel"), 0.5);
    sources.set(false);
    at(&mut document, 800);
    frame(&mut document, &sources);
    assert!(document.dom().element_by_id("panel").is_none());
    assert!(!document.is_animating());
}

#[test]
fn elements_inserted_or_shown_start_no_transition_without_a_starting_style() {
    let mut document = new_document(
        "div { opacity: 0.5; width: 10px; transition: opacity 1s linear, width 1s linear }",
        "<div id=\"a\" style=\"display: none\"></div><section id=\"s\"></section>",
        VIEWPORT,
    );
    document.paint();
    at(&mut document, 100);
    let dom = document.dom_mut();
    let a = dom.element_by_id("a").unwrap();
    dom.remove_style_property(a, "display").unwrap();
    let s = dom.element_by_id("s").unwrap();
    let b = dom.create_element("div").unwrap();
    dom.set_attribute(b, "id", "b").unwrap();
    dom.append_child(s, b).unwrap();
    document.paint();
    assert_eq!(opacity(&document, "a"), 0.5);
    assert_eq!(opacity(&document, "b"), 0.5);
    assert!(!document.is_animating());
    assert!(transition_events(&mut document).is_empty());
}

#[test]
fn transition_events_send_their_markup_actions_and_an_ended_document_does_no_work() {
    let mut document = bound_source(
        "<!DOCTYPE html><html><head></head><body>\
         <div id=\"a\" data-on-transitionend=\"done\"><div id=\"b\"></div></div></body></html>",
    );
    document.set_sheets(vec![sheet(
        "#b { opacity: 1; transition: opacity 100ms } #b.off { opacity: 0 }",
    )]);
    document.set_viewport(VIEWPORT);
    let sources = Open {
        open: false,
        revision: 1,
    };
    frame(&mut document, &sources);
    let b = document.dom().element_by_id("b").unwrap();
    document.dom_mut().toggle_class(b, "off", true).unwrap();
    frame(&mut document, &sources);
    at(&mut document, 200);
    frame(&mut document, &sources);
    frame(&mut document, &sources);
    let actions = document.take_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].name, "done");
    assert_eq!(actions[0].kind, EventKind::TransitionEnd);
    let motion = actions[0].event.motion.as_ref().unwrap();
    assert_eq!((motion.name.as_str(), motion.elapsed), ("opacity", 0.1));
    assert!(!document.is_animating());
    let done = *document.work();
    for ms in [300, 60_000] {
        at(&mut document, ms);
        document.paint();
        assert_eq!(*document.work(), done);
    }
}

/// A running transition of the model.
#[derive(Clone, Copy)]
struct Run {
    from: f64,
    to: f64,
    reversing_from: f64,
    factor: f64,
    start: f64,
    duration: f64,
    delay: f64,
}

impl Run {
    fn progress(&self, now: f64) -> f64 {
        if self.duration <= 0.0 {
            return if now - self.start >= self.delay {
                1.0
            } else {
                0.0
            };
        }
        ((now - self.start - self.delay) / self.duration).clamp(0.0, 1.0)
    }

    fn ended(&self, now: f64) -> bool {
        now - self.start >= self.delay + self.duration
    }

    fn value(&self, now: f64) -> f64 {
        self.from + (self.to - self.from) * self.progress(now)
    }
}

/// The transition rules of CSS Transitions for one property with a linear
/// easing function, as a simple model: the value of `opacity` over class
/// changes at given times.
struct Model {
    target: f64,
    run: Option<Run>,
    duration: f64,
    delay: f64,
}

impl Model {
    fn value(&mut self, now: f64) -> f64 {
        if self.run.is_some_and(|run| run.ended(now)) {
            self.run = None;
        }
        self.run.map_or(self.target, |run| run.value(now))
    }

    fn change(&mut self, now: f64, target: f64, enabled: bool) {
        let current = self.value(now);
        self.target = target;
        let fresh = |from: f64, reversing_from: f64, factor: f64, model: &Model| Run {
            from,
            to: target,
            reversing_from,
            factor,
            start: now,
            duration: model.duration * factor,
            delay: if model.delay < 0.0 {
                model.delay * factor
            } else {
                model.delay
            },
        };
        let runs = self.duration + self.delay > 0.0;
        match self.run {
            Some(_) if !enabled => self.run = None,
            Some(run) if run.to == target => {}
            Some(run) => {
                self.run = None;
                if current == target || !runs {
                } else if run.reversing_from == target {
                    let shortened = (run.progress(now) * run.factor + 1.0 - run.factor)
                        .abs()
                        .clamp(0.0, 1.0);
                    self.run = Some(fresh(current, run.to, shortened, self));
                } else {
                    self.run = Some(fresh(current, current, 1.0, self));
                }
            }
            None if enabled && runs && current != target => {
                self.run = Some(fresh(current, current, 1.0, self));
            }
            None => {}
        }
    }
}

#[test]
fn random_class_changes_and_clock_steps_follow_a_simple_model_of_the_transition_rules() {
    let mut random = Random::new(46);
    for case in 0..200 {
        let duration = [0, 100, 250, 400, 1000][random.below(5)];
        let delay = [-300, -100, 0, 0, 50, 200][random.below(6)];
        let css = format!(
            "#x {{ width: 5px; height: 5px; opacity: 1; transition: opacity {duration}ms linear {delay}ms }} \
             #x.a {{ opacity: 0 }} #x.b {{ opacity: 0.5 }} #x.still {{ transition-property: none }}"
        );
        // One document updated at every step, one only at its changes.
        let mut every = new_document(&css, "<div id=\"x\"></div>", VIEWPORT);
        let mut changes = new_document(&css, "<div id=\"x\"></div>", VIEWPORT);
        every.update_styles();
        changes.update_styles();
        let mut model = Model {
            target: 1.0,
            run: None,
            duration: f64::from(duration) / 1000.0,
            delay: f64::from(delay) / 1000.0,
        };
        let (mut classes, mut now) = ([false; 3], 0_u64);
        let mut log = Vec::new();
        for _ in 0..30 {
            if random.below(3) == 0 {
                let which = random.below(3);
                classes[which] = !classes[which];
                log.push(format!("{now}: {classes:?}"));
                for document in [&mut every, &mut changes] {
                    let dom = document.dom_mut();
                    let x = dom.element_by_id("x").unwrap();
                    dom.toggle_class(x, ["a", "b", "still"][which], classes[which])
                        .unwrap();
                    at(document, now);
                    document.update_styles();
                }
                let target = if classes[1] {
                    0.5
                } else if classes[0] {
                    0.0
                } else {
                    1.0
                };
                model.change(now as f64 / 1000.0, target, !classes[2]);
            } else {
                now += [10, 50, 125, 300][random.below(4)];
                at(&mut every, now);
                every.update_styles();
            }
            let expected = model.value(now as f64 / 1000.0);
            let found = opacity(&every, "x");
            assert!(
                (f64::from(found) - expected).abs() < 1e-4,
                "case {case} ({css}) at {now}: {found} for {expected}\n{}",
                log.join("\n")
            );
        }
        at(&mut changes, now);
        changes.update_styles();
        assert_eq!(
            opacity(&changes, "x"),
            opacity(&every, "x"),
            "case {case} ({css}) at {now}\n{}",
            log.join("\n")
        );
        assert_eq!(
            transition_events(&mut changes).len(),
            transition_events(&mut every).len(),
            "case {case}"
        );
    }
}

/// Transition times far past any real use (CSS clamps `1e39s` to the
/// largest `f32`), sampled over clock jumps of centuries: a combined
/// duration of 0 or less starts nothing, and every value is finite.
#[test]
fn extreme_transition_times_start_end_or_hold_over_huge_clock_jumps() {
    // (transition, width at 600 ms, at an hour and at 31,710 years, its
    // events, whether it runs at the end)
    let cases: [(&str, [f32; 3], &[&str], bool); 7] = [
        ("1s -1e30s linear", [100.0; 3], &[], false),
        ("1e30s -1e30s linear", [100.0; 3], &[], false),
        ("1e39s -1e39s linear", [100.0; 3], &[], false),
        (
            "1s 1e30s linear",
            [50.0; 3],
            &["transitionrun a width"],
            true,
        ),
        (
            "1e-30s linear",
            [100.0; 3],
            &[
                "transitionrun a width",
                "transitionstart a width",
                "transitionend a width",
            ],
            false,
        ),
        (
            "1e30s linear",
            [50.0; 3],
            &["transitionrun a width", "transitionstart a width"],
            true,
        ),
        (
            "1s steps(65536, jump-both)",
            [55.0002, 100.0, 100.0],
            &[
                "transitionrun a width",
                "transitionstart a width",
                "transitionend a width",
            ],
            false,
        ),
    ];
    for (transition, widths, expected, runs) in cases {
        let mut document = new_document(
            &format!(
                "#a {{ width: 50px; height: 5px; transition: width {transition} }} \
                 #a.on {{ width: 100px }}"
            ),
            "<div id=\"a\"></div>",
            VIEWPORT,
        );
        document.paint();
        at(&mut document, 500);
        let dom = document.dom_mut();
        let a = dom.element_by_id("a").unwrap();
        dom.toggle_class(a, "on", true).unwrap();
        document.paint();
        let mut events = Vec::new();
        for (ms, expected) in [600, 3_600_000, 1_000_000_000_000_000]
            .into_iter()
            .zip(widths)
        {
            at(&mut document, ms);
            document.paint();
            let found = match &style_of(&document, "a").unwrap().width {
                crate::css::values::LengthPercentageAuto::LengthPercentage(
                    crate::css::values::LengthPercentage::Length(crate::css::values::Length::Px(
                        px,
                    )),
                ) => *px,
                other => panic!("{other:?}"),
            };
            assert!(
                (found - expected).abs() < 1e-3,
                "{transition} at {ms}: {found}"
            );
            events.extend(transition_events(&mut document));
        }
        document.set_clock(Clock {
            scene: Duration::MAX,
            real: Duration::MAX,
        });
        document.paint();
        assert!(style_of(&document, "a").is_some());
        assert_eq!(events, expected, "{transition}");
        assert_eq!(document.is_animating(), runs, "{transition}");
    }
}

/// Animations, transitions, entries from `@starting-style`, smooth scrolls
/// and DOM changes together. No animated or transitioned property is
/// inherited: an element whose inherited values move restyles at the
/// samples that see them, and its transitions start or retarget there.
const MIXED: &str = "body { margin: 0 } #s { overflow: auto; height: 40px; scroll-behavior: smooth } \
     div { height: 6px; width: 20px; opacity: 1; \
     transition: width 300ms linear, opacity 200ms ease 50ms, transform 250ms ease-in -100ms, \
     background-color 150ms steps(3) 0s, margin-left 120ms cubic-bezier(0.2, -0.6, 0.8, 1.6) } \
     @starting-style { div { opacity: 0; margin-left: 9px } } \
     @keyframes w { from { width: 10px } to { width: 60px } } \
     @keyframes o { 0% { opacity: 0.2 } 50% { opacity: 0.9 } } \
     @keyframes t { to { transform: rotate(90deg) } } \
     @keyframes c { 30% { padding-left: 7px; border-top-color: red } } \
     .a { animation: w 400ms infinite alternate } .b { animation: o 300ms 2 50ms both } \
     .c { animation: t 500ms linear infinite } .d { animation: c 350ms 3 reverse } \
     .w { width: 35px } .o { opacity: 0.4 } .t { transform: translate(5px) } \
     .g { background-color: red } .m { margin-left: 4px } .n { display: none } \
     .p { animation-play-state: paused } .x { transition: none }";

const MIXED_CLASSES: [&str; 13] = [
    "a", "b", "c", "d", "w", "o", "t", "g", "m", "n", "p", "x", "w",
];

#[test]
fn transitions_animations_entries_scrolls_and_dom_changes_sampled_rarely_equal_those_sampled_every_step()
 {
    use crate::{ScrollBehavior, dump};
    let body = "<div id=\"s\"><div id=\"e0\"><div id=\"e1\"></div></div><div id=\"e2\"></div>\
                <div id=\"e3\"><div id=\"e4\"><div id=\"e5\"></div></div></div>\
                <div id=\"tall\" style=\"height: 200px\"></div></div>";
    let mut random = Random::new(61);
    let mut compared = 0;
    for case in 0..60 {
        // One document updated at every step, one only at its changes.
        let mut every = new_document(MIXED, body, VIEWPORT);
        let mut changes = new_document(MIXED, body, VIEWPORT);
        every.paint();
        changes.paint();
        let (mut now, mut log, mut created) = (0_u64, Vec::new(), 0);
        for _ in 0..40 {
            let divs = |document: &Document| -> Vec<_> {
                let dom = document.dom();
                dom.descendants(dom.root())
                    .filter(|&node| dom.tag(node) == Some("div"))
                    .collect()
            };
            let count = divs(&every).len();
            let pick = random.below(count);
            let change = match random.below(8) {
                0 | 1 => {
                    let class = random.pick(&MIXED_CLASSES);
                    let on = random.below(3) != 0;
                    Some(format!("div {pick} class {class} {on}"))
                        .map(|text| (text, Change::Class(class, on)))
                }
                2 => {
                    let class = random.pick(&MIXED_CLASSES);
                    Some((
                        format!("insert .{class} into div {pick}"),
                        Change::Insert(class),
                    ))
                }
                3 if pick > 0 && count > 4 => Some((format!("remove div {pick}"), Change::Remove)),
                4 => {
                    let by = random.below(60) as f32 - 20.0;
                    Some((format!("scroll by {by}"), Change::Scroll(by)))
                }
                _ => None,
            };
            if let Some((text, change)) = change {
                log.push(format!("{now}: {text}"));
                for document in [&mut every, &mut changes] {
                    at(document, now);
                    let node = divs(document)[pick];
                    let dom = document.dom_mut();
                    match change {
                        Change::Class(class, on) => dom.toggle_class(node, class, on).unwrap(),
                        Change::Insert(class) => {
                            let child = dom.create_element("div").unwrap();
                            dom.set_attribute(child, "class", class).unwrap();
                            dom.set_attribute(child, "id", &format!("n{created}"))
                                .unwrap();
                            dom.append_child(node, child).unwrap();
                        }
                        Change::Remove => dom.remove(node),
                        Change::Scroll(by) => {
                            // A glide goes on from the offset of the last
                            // sample, as a browser's from its last frame.
                            let s = dom.element_by_id("s").unwrap();
                            document.paint();
                            document.scroll_by_with(s, 0.0, by, ScrollBehavior::Auto);
                        }
                    }
                    document.paint();
                }
                created += usize::from(matches!(change, Change::Insert(_)));
            } else {
                now += [1, 7, 16, 40, 130][random.below(5)];
                at(&mut every, now);
                every.paint();
            }
            if random.below(6) == 0 {
                at(&mut changes, now);
                changes.paint();
                compared += 1;
                let (dom, other) = (every.dom(), changes.dom());
                for (node, same) in dom
                    .descendants(dom.root())
                    .zip(other.descendants(other.root()))
                {
                    assert_eq!(
                        every.style(node),
                        changes.style(same),
                        "case {case} at {now}, {:?}:\n{}",
                        dom.id(node),
                        log.join("\n")
                    );
                }
                assert_eq!(
                    every.scroll_offset(dom.element_by_id("s").unwrap()),
                    changes.scroll_offset(other.element_by_id("s").unwrap()),
                    "case {case} at {now}:\n{}",
                    log.join("\n")
                );
                assert_eq!(
                    dump::display_list(&every),
                    dump::display_list(&changes),
                    "case {case} at {now}:\n{}",
                    log.join("\n")
                );
                let (mut seen, mut found) = (
                    transition_events(&mut every),
                    transition_events(&mut changes),
                );
                // Iterations crossed between samples send one event, and a
                // removed element's events reach no one (`?`): whether one
                // ended before its removal depends on the samples.
                let kept =
                    |event: &String| event.starts_with("transition") && !event.contains(" ? ");
                seen.retain(kept);
                found.retain(kept);
                seen.sort();
                found.sort();
                assert_eq!(seen, found, "case {case} at {now}:\n{}", log.join("\n"));
            }
        }
    }
    assert!(compared > 300, "{compared}");
}

#[derive(Clone, Copy)]
enum Change {
    Class(&'static str, bool),
    Insert(&'static str),
    Remove,
    Scroll(f32),
}
