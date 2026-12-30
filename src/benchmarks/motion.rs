//! Animations and transitions in the document of 1,000 elements with text.

use std::time::{Duration, Instant};

use super::{documents::*, limits::*, measure::*};
use crate::{Clock, Document, ElementState, Formatters, Input, Work, test_support::TestFonts};

const KEYFRAMES: &str = "@keyframes spin { from { transform: rotate(5deg) } to { transform: rotate(355deg) } } \
     @keyframes dim { from { opacity: 0.2 } to { opacity: 0.9 } } \
     @keyframes tint { to { background-color: rgb(0, 200, 0) } } \
     @keyframes widen { to { width: 40px } }";

/// Measures frames of 16 ms, up to the encoding, and prints one table. See
/// [`ANIMATIONS`] and [`MOVING_ELEMENTS`] for what moves.
///
/// Also measures a document whose animations have ended. Its frames do no work.
#[test]
#[ignore]
fn the_motion_benchmark_meets_the_performance_targets() {
    let mut fonts = TestFonts::ahem();
    println!(
        "motion benchmark: the text document, frames of 16 ms{}",
        if cfg!(feature = "plugin") {
            ", up to the patched encoding"
        } else {
            ""
        }
    );
    for animation in ANIMATIONS {
        animation.check(&mut fonts);
    }
    for element in MOVING_ELEMENTS {
        element.check(&mut fonts);
    }
    check_ended_animations(&mut fonts);
}

/// What a frame of an animation has to do.
enum Cost {
    /// Nothing but a change of the tables of the display list.
    Tables,
    /// Painting the element.
    Paint,
    /// Laying out the row of the element.
    Layout,
}

/// Elements that animate one property.
struct Animation {
    property: &'static str,
    css: &'static str,
    elements: u64,
    cost: Cost,
    limit: Duration,
}

const ANIMATIONS: [Animation; 5] = [
    Animation {
        property: "transform",
        css: "#row99 { animation: spin 1s linear infinite }",
        elements: 1,
        cost: Cost::Tables,
        limit: ONE_MOVING,
    },
    Animation {
        property: "opacity",
        css: "#row99 { animation: dim 1s linear infinite }",
        elements: 1,
        cost: Cost::Tables,
        limit: ONE_MOVING,
    },
    Animation {
        property: "transform",
        css: ".row { animation: spin 1s linear infinite }",
        elements: 100,
        cost: Cost::Tables,
        limit: HUNDRED_MOVING,
    },
    Animation {
        property: "color",
        css: "#row99 { animation: tint 1s infinite alternate }",
        elements: 1,
        cost: Cost::Paint,
        limit: ONE_COLOR,
    },
    Animation {
        property: "width",
        css: "#row99 > i { animation: widen 1s infinite alternate }",
        elements: 1,
        cost: Cost::Layout,
        limit: ONE_WIDTH,
    },
];

impl Animation {
    fn check(&self, fonts: &mut TestFonts) {
        let mut document = motion_document(self.css, fonts);
        let Frames {
            time,
            work,
            patched,
        } = measure_frames(&mut document, fonts, None);
        let what = format!("{} element(s) animating {}", self.elements, self.property);
        assert_eq!(work.animated, 200 * self.elements, "{what}");
        assert_eq!(patched, 200, "{what} was encoded whole");
        match self.cost {
            Cost::Tables => check_only_tables(&what, work),
            // If the color of a frame differs from the last one, the row gets a
            // new style, and its three children are styled again.
            Cost::Paint => assert!(
                work.laid_out == 0 && work.painted > 100 && work.styled == 3 * work.painted,
                "{what} did more than paint: {work:?}"
            ),
            // Only the row, its items and its ancestors are laid out, not the
            // 1,000 boxes of the document.
            Cost::Layout => assert!(
                work.styled == 0
                    && work.laid_out > 0
                    && work.laid_out <= 200 * 20
                    && work.painted > 100,
                "{what} did other work: {work:?}"
            ),
        }
        println!(
            "{what}: {time:.1?} a frame (median of 200; laid out {}, painted {})",
            work.laid_out, work.painted
        );
        let limit = self.limit;
        assert!(
            time <= limit,
            "a frame of {what} took {time:?}, more than {limit:?}"
        );
    }
}

/// What makes the element `#row0` interesting.
#[derive(PartialEq)]
enum Setup {
    /// A still pointer is over it, so hover is computed again in each frame
    /// that moves it.
    Hovered,
    /// The class `on` starts a transition instead of an animation.
    Transition,
}

/// The element `#row0`, which moves for a small cost in each frame.
struct MovingElement {
    what: &'static str,
    css: &'static str,
    setup: Setup,
}

const MOVING_ELEMENTS: [MovingElement; 4] = [
    MovingElement {
        what: "one element animating transform, the pointer over it",
        css: "#row0 { animation: spin 1s linear infinite }",
        setup: Setup::Hovered,
    },
    MovingElement {
        what: "one element animating opacity, the pointer over it",
        css: "#row0 { animation: dim 1s linear infinite }",
        setup: Setup::Hovered,
    },
    MovingElement {
        what: "one element transitioning transform",
        css: "#row0 { transform: rotate(5deg); transition: transform 10s linear } \
              #row0.on { transform: rotate(300deg) }",
        setup: Setup::Transition,
    },
    MovingElement {
        what: "one element transitioning opacity",
        css: "#row0 { opacity: 0.2; transition: opacity 10s linear } \
              #row0.on { opacity: 0.9 }",
        setup: Setup::Transition,
    },
];

impl MovingElement {
    fn check(&self, fonts: &mut TestFonts) {
        let what = self.what;
        let mut document = motion_document(self.css, fonts);
        let row = document.dom().element_by_id("row0").unwrap();
        let pointer = match self.setup {
            Setup::Hovered => Some(center(&document, row)),
            Setup::Transition => {
                document.dom_mut().toggle_class(row, "on", true).unwrap();
                document.update(&mut fonts.env());
                assert!(document.is_animating(), "{what} started nothing");
                None
            }
        };
        let Frames {
            time,
            work,
            patched,
        } = measure_frames(&mut document, fonts, pointer);
        assert_eq!(work.animated, 200, "{what}");
        assert_eq!(patched, 200, "{what} was encoded whole");
        check_only_tables(what, work);
        println!("{what}: {time:.1?} a frame (median of 200)");
        assert!(
            time <= ONE_MOVING,
            "a frame of {what} took {time:?}, more than {ONE_MOVING:?}"
        );
    }
}

fn check_only_tables(what: &str, work: Work) {
    assert_eq!(
        (work.styled, work.laid_out, work.painted),
        (0, 0, 0),
        "{what} styled, laid out or painted items"
    );
}

/// The text document with the [`KEYFRAMES`] and `css`, updated at time 0.
fn motion_document(css: &str, fonts: &mut TestFonts) -> Document {
    let (text_css, body) = text_benchmark();
    let css = format!("{text_css} {KEYFRAMES} {css}");
    updated_document(&page(&body), &css, fonts)
}

/// Sets both clocks of `document`.
fn set_time(document: &mut Document, at: Duration) {
    document.set_clock(Clock {
        scene: at,
        real: at,
    });
}

/// What 200 frames took.
struct Frames {
    /// The median time of a frame.
    time: Duration,
    /// The work of all frames.
    work: Work,
    /// How many frames were encoded without encoding everything.
    patched: usize,
}

/// Runs 200 frames of 16 ms. With a pointer, each frame also computes hover
/// again, as the plugin does.
///
/// Then checks that the display list and the encoding equal whole ones, and
/// hover that of a hit test without the kept grid.
fn measure_frames(
    document: &mut Document,
    fonts: &mut TestFonts,
    pointer: Option<(f32, f32)>,
) -> Frames {
    let mut encoding = Encoding::new(document);
    let formatters = Formatters::new();
    if let Some((x, y)) = pointer {
        let input = Input::PointerMove { x, y };
        send(document, input, &NoSources, &formatters);
        document.update(&mut fonts.env());
        document.dispatch_frame_events(&NoSources, &formatters);
    }
    let work = *document.work();
    let mut patched = 0;
    let time = median_of(200, |frame| {
        set_time(document, Duration::from_millis(16 * (u64::from(frame) + 1)));
        document.update(&mut fonts.env());
        // Like the plugin, which encodes only a list with a new revision.
        patched += usize::from(encoding.is_current(document) || encoding.update(document));
        if pointer.is_some() {
            document.dispatch_frame_events(&NoSources, &formatters);
        }
    });
    let work = *document.work() - work;
    if let Some((x, y)) = pointer {
        check_hover(document, x, y);
    }
    assert!(
        document
            .display_list()
            .same_content(&document.whole_display_list())
    );
    encoding.check(document);
    Frames {
        time,
        work,
        patched,
    }
}

/// Checks that the element at a point and its ancestors are hovered, and no
/// others.
fn check_hover(document: &Document, x: f32, y: f32) {
    let dom = document.dom();
    let is_hovered = |node| dom.state(node).contains(ElementState::HOVER);
    let hit = document.whole_elements_at(x, y).first().copied();
    assert!(hit.is_some_and(is_hovered));
    let hovered = dom
        .descendants(dom.root())
        .filter(|&node| is_hovered(node))
        .count();
    // The root of the tree is no element.
    let expected = std::iter::successors(hit, |&node| dom.parent(node)).count() - 1;
    assert_eq!(hovered, expected);
}

/// Measures frames of a document whose animations have ended and that declares
/// transitions, of which none runs.
fn check_ended_animations(fonts: &mut TestFonts) {
    let css = "p, .row { transition: opacity 1s, transform 2s } #row99 { animation: dim 100ms }";
    let mut document = motion_document(css, fonts);
    set_time(&mut document, Duration::from_millis(200));
    document.update(&mut fonts.env());
    document.update_bindings(&Line::new(), &Formatters::new());
    assert!(!document.is_animating());
    let work = *document.work();
    let mut times: Vec<Duration> = (0..1000)
        .map(|frame| {
            let at = Duration::from_millis(216 + 16 * frame);
            let begin = Instant::now();
            set_time(&mut document, at);
            document.update(&mut fonts.env());
            begin.elapsed()
        })
        .collect();
    assert_eq!(*document.work(), work, "an idle frame did work");
    let idle = median(&mut times);

    println!(
        "frame of a document whose animations ended, with transitions declared: {idle:.1?} (median of 1,000, no work)"
    );
    assert!(
        idle < UNCHANGED,
        "an idle frame took {idle:?}, not under {UNCHANGED:?}"
    );
}
