//! Animations and transitions. Frames that change only transforms and
//! opacities change only the tables of the display list.

use std::time::Duration;

use super::{random_run::Log, *};
use crate::{Clock, Formatters, Input, MemoryClipboard};

/// The sheet of [`motion_sequence`].
///
/// Most animations are of transforms and opacities. Some of their values cannot
/// be kept in the tables of the display list: an opacity of 0 or 1, and no
/// transform. One animation is of a color. The other classes give them shadows,
/// scrolling, clips, split boxes and inline groups to move.
const MOTION: &str = "body { margin: 0; font: 10px/1.2 Ahem } \
     div, p { margin: 2px; padding: 1px } \
     @keyframes spin { from { transform: rotate(5deg) } to { transform: rotate(185deg) skewX(3deg) } } \
     @keyframes slide { from { transform: translate(0.5px, 3px) } to { transform: translate(17px, 1.25px) } } \
     @keyframes grow { from { transform: scale(1) } to { transform: scale(1.5) translate(2px) } } \
     @keyframes dim { from { opacity: 0.2 } to { opacity: 0.85 } } \
     @keyframes flash { from { opacity: 0 } 50% { opacity: 0.5 } to { opacity: 1 } } \
     @keyframes both { from { opacity: 0.4; transform: rotate(-20deg) } to { opacity: 0.7; transform: rotate(30deg) } } \
     @keyframes tint { to { color: rgb(0, 200, 0) } } \
     .a0 { animation: spin 700ms linear infinite } .a1 { animation: slide 300ms 2 alternate } \
     .a2 { animation: grow 450ms 100ms infinite } .a3 { animation: dim 500ms infinite alternate } \
     .a4 { animation: flash 400ms infinite } .a5 { animation: both 600ms ease-in-out infinite } \
     .a6 { animation: tint 350ms infinite } \
     .sh { box-shadow: 2px 3px 4px rgb(0, 0, 0) } .bg { background: rgb(40, 90, 200) } \
     .sc { overflow: auto; height: 30px } .cl { overflow: hidden; height: 24px; border-radius: 4px } \
     .ab { position: absolute; left: 30px; top: 20px; width: 40px; height: 20px } \
     .st { transform: rotate(3deg) } .half { opacity: 0.5 } .no { display: none }";

/// The classes of [`MOTION`] that change.
const MOTION_CLASSES: [&str; 14] = [
    "a0", "a1", "a2", "a3", "a4", "a5", "a6", "sh", "bg", "sc", "cl", "ab", "st", "half",
];

struct NoSources;

impl crate::Sources for NoSources {
    fn revision(&self, _: &str) -> Option<u64> {
        None
    }

    fn value(&self, _: &str) -> Option<&dyn bevy_reflect::PartialReflect> {
        None
    }
}

/// Points that cover where the animated documents have boxes, in CSS px.
fn motion_grid() -> impl Iterator<Item = (f32, f32)> {
    (0..24).map(|index| ((index % 6) as f32 * 33.5, (index / 6) as f32 * 37.25))
}

/// Sets both clocks of `document` to `ms`.
fn set_time(document: &mut Document, ms: u64, log: &mut Log) {
    log.add(format!("clock at {ms} ms"));
    let at = Duration::from_millis(ms);
    document.set_clock(Clock {
        scene: at,
        real: at,
    });
}

/// Moves the pointer over `document`.
fn move_pointer(document: &mut Document, (x, y): (f32, f32), log: &mut Log) {
    log.add(format!("pointer at {x} {y}"));
    document.handle(
        Input::PointerMove { x, y },
        &NoSources,
        &Formatters::new(),
        &mut MemoryClipboard::default(),
    );
}

/// Runs the random sequence `seed` on a random document of animated elements,
/// and calls `check` after each update.
///
/// The clock moves on, classes change, the document scrolls and the pointer
/// moves. After each update, the display list must equal one built whole. The
/// elements under a grid of points and the hovered elements must be those that
/// a hit test without the kept grid finds.
///
/// Odd seeds have no text, so their groups fade their items one by one. Every
/// fourth seed only fades. Returns how many updates changed only the tables of
/// the display list.
pub(crate) fn motion_sequence(
    seed: u64,
    mut check: impl FnMut(&Document) -> Result<(), String>,
) -> Result<usize, String> {
    let mut random = Random::new(seed);
    let classes = match seed % 4 {
        2 => &["a3", "a4", "half", "sh", "cl"],
        _ => &MOTION_CLASSES[..],
    };
    let body = motion_body(&mut random, classes, seed.is_multiple_of(2));
    let (document, mut fonts, _) = updated(MOTION, &body);
    let mut motion = MotionRun {
        document,
        time: 0,
        pointer: (0.0, 0.0),
        log: Log::new(seed),
    };
    let mut only_tables = 0;
    for _ in 0..40 {
        motion.step(&mut random, classes);
        let document = &mut motion.document;
        let (painted, revision) = (document.work().painted, document.display_list().revision);
        checked_update(document, &mut fonts)
            .and_then(|()| check(document))
            .map_err(|error| motion.log.failure(error))?;
        let list = document.display_list();
        only_tables += usize::from(document.work().painted == painted && list.revision != revision);
        check_grid(document, motion_grid()).map_err(|error| motion.log.failure(error))?;
        document.update_bindings(&NoSources, &Formatters::new());
        check_hover(document, motion.pointer).map_err(|error| motion.log.failure(error))?;
    }
    Ok(only_tables)
}

/// The body of a document of [`motion_sequence`]: twelve boxes with random
/// `classes` and content, which has text only if `with_text`.
fn motion_body(random: &mut Random, classes: &[&str], with_text: bool) -> String {
    let mut body = String::new();
    for index in 0..12 {
        let class = (0..random.below(3))
            .map(|_| random.pick(classes))
            .collect::<Vec<_>>()
            .join(" ");
        let kind = if with_text {
            random.below(5)
        } else {
            3 + random.below(2)
        };
        let inner = match kind {
            0 => format!("text {index} <span class=\"{class}\">in <b>line</b></span>"),
            1 => format!("<span class=\"half\">a<div class=\"{class}\">split</div>b</span>"),
            2 => format!("<p class=\"{class} bg\">deep {index}</p><p>more</p><p>and more</p>"),
            3 => format!("<p class=\"{class} bg\"></p>"),
            _ => String::new(),
        };
        body.push_str(&format!("<div class=\"{class} bg\">{inner}</div>"));
    }
    body
}

/// A document of [`motion_sequence`] and where its clock and pointer are.
struct MotionRun {
    document: Document,
    /// In milliseconds.
    time: u64,
    pointer: (f32, f32),
    log: Log,
}

impl MotionRun {
    /// Mostly moves the clock on. Sometimes changes a class of `classes`, moves
    /// the pointer or scrolls.
    fn step(&mut self, random: &mut Random, classes: &[&str]) {
        match random.below(10) {
            0 => {
                let dom = self.document.dom();
                let elements: Vec<NodeId> = dom
                    .descendants(dom.root())
                    .filter(|&node| dom.tag(node).is_some())
                    .collect();
                let node = elements[random.below(elements.len())];
                let class = random.pick(classes);
                self.log.add(format!("class {class} on {node:?}"));
                let dom = self.document.dom_mut();
                dom.set_attribute(node, "class", class).unwrap();
            }
            1 => {
                self.pointer = (random.below(200) as f32, random.below(150) as f32);
                move_pointer(&mut self.document, self.pointer, &mut self.log);
            }
            2 => {
                // A scroll in the frame of a clock step.
                self.scroll(random);
                self.time += random.below(60) as u64;
                set_time(&mut self.document, self.time, &mut self.log);
            }
            _ => {
                self.time += random.below(120) as u64;
                set_time(&mut self.document, self.time, &mut self.log);
            }
        }
    }

    fn scroll(&mut self, random: &mut Random) {
        let dom = self.document.dom();
        let scrollers: Vec<NodeId> = dom
            .descendants(dom.root())
            .filter(|&node| self.document.scroll_range(node).is_some())
            .collect();
        if let Some(&node) = scrollers.get(random.below(scrollers.len())) {
            let by = random.below(30) as f32 - 10.0;
            self.log.add(format!("scroll {node:?} by {by}"));
            self.document.scroll_by(node, 0.0, by);
        }
    }
}

/// Checks that the hovered elements are the one under `pointer` and its
/// ancestors, once the pointer has moved over the document.
fn check_hover(document: &Document, pointer: (f32, f32)) -> Result<(), String> {
    let dom = document.dom();
    let mut hovered: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.state(node).contains(ElementState::HOVER))
        .collect();
    let hit = document
        .whole_elements_at(pointer.0, pointer.1)
        .first()
        .copied();
    let mut expected: Vec<NodeId> = std::iter::successors(hit, |&node| dom.parent(node))
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    hovered.sort_unstable_by_key(|node| node.index());
    expected.sort_unstable_by_key(|node| node.index());
    if document.interaction().pointer().is_some() && hovered != expected {
        return Err(format!(
            "hovered {hovered:?}, an uncached hit test finds {expected:?}"
        ));
    }
    Ok(())
}

#[test]
fn random_animation_frames_patch_the_tables_into_what_a_whole_build_paints_and_hover_follows() {
    let mut tables = 0;
    for seed in 0..80 {
        tables += motion_sequence(seed, |_| Ok(())).unwrap_or_else(|error| panic!("{error}"));
    }
    assert!(
        tables > 400,
        "only {tables} updates changed the tables alone"
    );
}

#[test]
fn transforms_and_opacities_of_animations_change_the_tables_alone_and_the_others_fall_back() {
    let css = "body { margin: 0 } div { width: 20px; height: 20px; background: red } \
               @keyframes t { from { transform: rotate(10deg) } 50% { transform: rotate(0deg) } \
               to { transform: rotate(40deg) } } \
               @keyframes o { from { opacity: 0.5 } 50% { opacity: 1 } to { opacity: 0.2 } } \
               @keyframes z { from { opacity: 0.5 } 50% { opacity: 0 } to { opacity: 0.2 } } \
               #t { animation: t 1s linear } #o { animation: o 1s linear } #z { animation: z 1s linear }";
    for id in ["t", "o", "z"] {
        let body = "<div id=\"t\"></div><div id=\"o\"></div><div id=\"z\"></div><p>still</p>"
            .replace(
                &format!("id=\"{id}\""),
                &format!("id=\"{id}\" class=\"on\""),
            );
        let css = css.replace(&format!("#{id} {{"), &format!("#{id}.on {{"));
        let others = ["t", "o", "z"].map(|other| match other == id {
            true => String::new(),
            false => format!("#{other} {{ animation: none }}"),
        });
        let css = format!("{css} {}", others.concat());
        let (mut document, mut fonts, _) = updated(&css, &body);
        // The time in ms, and whether only the tables change.
        for (ms, alone) in [
            (100, true),
            (200, true),
            (500, false),
            (600, false),
            (700, true),
        ] {
            let at = std::time::Duration::from_millis(ms);
            document.set_clock(crate::Clock {
                scene: at,
                real: at,
            });
            let before = *document.work();
            checked_update(&mut document, &mut fonts)
                .unwrap_or_else(|error| panic!("{id} {ms}: {error}"));
            let work = *document.work() - before;
            assert_eq!(work.animated, 1, "{id} {ms}");
            assert_eq!(work.styled + work.laid_out, 0, "{id} {ms}");
            assert_eq!(work.painted == 0, alone, "{id} at {ms} ms");
        }
    }
}

#[test]
fn transforms_and_opacities_of_transitions_change_the_tables_alone_and_the_others_fall_back() {
    let css = "body { margin: 0 } div { width: 20px; height: 20px; background: red; \
               transition: transform 1s linear, opacity 1s linear } \
               #t { transform: rotate(10deg) } #t.on { transform: rotate(40deg) } \
               #i { transform: rotate(10deg) } #i.on { transform: none } \
               #o { opacity: 0.5 } #o.on { opacity: 0.2 } \
               #f { opacity: 0.5 } #f.on { opacity: 1 }";
    // The id, and whether only the tables change at the end, where there is no
    // transform or an opacity of 1.
    for (id, alone) in [("t", true), ("i", false), ("o", true), ("f", false)] {
        let body = "<div id=t></div><div id=i></div><div id=o></div><div id=f></div><p>still</p>";
        let (mut document, mut fonts, _) = updated(css, body);
        let node = document.dom().element_by_id(id).unwrap();
        document.dom_mut().toggle_class(node, "on", true).unwrap();
        checked_update(&mut document, &mut fonts).unwrap_or_else(|error| panic!("{id}: {error}"));
        assert!(document.is_animating(), "{id}");
        for ms in [100, 300, 600, 900, 1100] {
            let alone = alone || ms < 1000;
            let at = std::time::Duration::from_millis(ms);
            document.set_clock(crate::Clock {
                scene: at,
                real: at,
            });
            let before = *document.work();
            checked_update(&mut document, &mut fonts)
                .unwrap_or_else(|error| panic!("{id} {ms}: {error}"));
            let work = *document.work() - before;
            assert_eq!(work.animated, 1, "{id} {ms}");
            if ms < 1000 {
                assert_eq!(work.styled + work.laid_out, 0, "{id} {ms}");
            }
            assert_eq!(work.painted == 0, alone, "{id} at {ms} ms");
        }
    }
}

#[test]
fn frames_whose_spaces_or_groups_the_tables_cannot_keep_build_the_list_whole() {
    // The CSS, and the frames in ms with whether only the tables change.
    let cases = [
        // A shadow along the axes is snapped to the pixels of the document if
        // its space is not at whole pixels.
        (
            "#a { box-shadow: 2px 2px 3px black; animation: s 1s linear } \
             @keyframes s { from { transform: translate(0.25px, 1px) } to { transform: translate(10.25px, 1px) } }",
            &[(100, false), (300, false)][..],
        ),
        // A shadow in a turned space is not snapped.
        (
            "#a { box-shadow: 2px 2px 3px black; animation: s 1s linear } \
             @keyframes s { from { transform: rotate(10deg) } to { transform: rotate(40deg) } }",
            &[(100, true), (300, true)][..],
        ),
        // When a translation becomes a turn, a box between whole pixels is put
        // on them. Its content moves in its space.
        (
            "#a { margin-left: 2.5px; animation: s 1s linear } \
             @keyframes s { from { transform: translate(3px) } to { transform: rotate(20deg) } }",
            &[(100, false), (300, true)][..],
        ),
        // A translation changes only the table, whether it keeps whole pixels
        // or not. The encoding decides about the snapping of the text.
        (
            "#a { animation: s 1s linear } \
             @keyframes s { from { transform: translate(2px) } to { transform: translate(6px) } }",
            &[(250, true), (300, true), (500, true)][..],
        ),
        // A group inside a group that shows nothing.
        (
            "#b { opacity: 0 } #a { animation: o 1s linear } \
             @keyframes o { from { opacity: 0.2 } to { opacity: 0.8 } }",
            &[(100, false), (300, false)][..],
        ),
        // The same group when it shows again.
        (
            "#b { animation: o 1s linear } #a { opacity: 0.5 } \
             @keyframes o { from { opacity: 0 } to { opacity: 0.8 } }",
            &[(100, false), (300, true)][..],
        ),
    ];
    let body = "<div id=\"b\"><div id=\"a\" style=\"width: 20px; height: 10px; background: red\">ab</div></div><p>still</p>";
    for (css, frames) in cases {
        let css = format!("body {{ margin: 0; font: 10px Ahem }} {css}");
        let (mut document, mut fonts, _) = updated(&css, body);
        for &(ms, alone) in frames {
            let at = std::time::Duration::from_millis(ms);
            document.set_clock(crate::Clock {
                scene: at,
                real: at,
            });
            let before = *document.work();
            checked_update(&mut document, &mut fonts)
                .unwrap_or_else(|error| panic!("{css} at {ms} ms: {error}"));
            let work = *document.work() - before;
            assert_eq!(work.laid_out, 0, "{css} at {ms} ms");
            assert_eq!(work.painted == 0, alone, "{css} at {ms} ms");
        }
    }
}

/// Transitions of transforms and opacities, over clips, scrolling and text.
/// Class changes give them new targets, reverse them and cancel them. Some
/// values cannot be kept in the tables: no transform, and an opacity of 0 or 1.
const TRANSITIONED: &str = "body { margin: 0; font: 10px/1.2 Ahem } \
     div, p { margin: 2px; padding: 1px; background: rgb(40, 90, 200); \
     transition: transform 230ms linear, opacity 170ms ease-out 30ms } \
     .r { transform: rotate(25deg) } .s { transform: scale(1.4) translate(3px) } \
     .m { transform: translate(7.5px, 2px) } .n { transform: translate(-6px, 15px) } .f { opacity: 0.3 } .z { opacity: 0 } \
     .h { opacity: 0.8 } .x { transition: none } .cl { overflow: hidden; height: 22px } \
     .sc { overflow: auto; height: 26px } .st { transform: rotate(-4deg) }";

#[test]
fn random_transitions_patch_the_tables_into_what_a_whole_build_paints_and_hits() {
    let classes = ["r", "s", "m", "n", "f", "z", "h", "x", "cl", "sc", "st"];
    let mut only_tables = 0;
    for seed in 0..40 {
        let mut random = Random::new(seed + 100);
        let mut body = String::new();
        for index in 0..10 {
            let class = random.pick(&classes);
            let inner = match random.below(3) {
                0 => format!("text {index} <span class=\"{class}\">in line</span>"),
                1 => format!("<p class=\"{class}\">deep</p><p>more</p>"),
                _ => String::new(),
            };
            body.push_str(&format!("<div class=\"{class}\">{inner}</div>"));
        }
        let (mut document, mut fonts, _) = updated(TRANSITIONED, &body);
        let (mut time, mut log) = (0, Log::new(seed));
        for _ in 0..40 {
            match random.below(6) {
                0 | 1 => {
                    let dom = document.dom();
                    let elements: Vec<NodeId> = dom
                        .descendants(dom.root())
                        .filter(|&node| matches!(dom.tag(node), Some("div" | "p" | "span")))
                        .collect();
                    let node = elements[random.below(elements.len())];
                    let class = random.pick(&classes);
                    let on = random.below(2) == 0;
                    log.add(format!("class {class} {on} on {node:?}"));
                    document.dom_mut().toggle_class(node, class, on).unwrap();
                }
                2 => {
                    let at = (random.below(200) as f32, random.below(150) as f32);
                    move_pointer(&mut document, at, &mut log);
                }
                _ => {
                    time += [5, 16, 40, 90][random.below(4)];
                    set_time(&mut document, time, &mut log);
                }
            }
            let (painted, revision) = (document.work().painted, document.display_list().revision);
            checked_update(&mut document, &mut fonts)
                .and_then(|()| check_grid(&document, motion_grid()))
                .unwrap_or_else(|error| panic!("{}", log.failure(error)));
            let list = document.display_list();
            only_tables +=
                usize::from(document.work().painted == painted && list.revision != revision);
        }
    }
    assert!(
        only_tables > 200,
        "only {only_tables} updates changed the tables alone"
    );
}
