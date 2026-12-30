//! An animation that is sampled after many small steps of the clock equals one
//! that is sampled after one step to the same time.
//!
//! An input is a style sheet and a sequence of steps ([`sheet_and_steps`]).
//! The sheet comes after [`MOTION`] and the fixed sheet of `ui_mutate`. A step
//! is a step of the clock (from a millisecond to many years, over which
//! nothing may loop), a class that is toggled (which starts, reverses and
//! cancels transitions), one of the changes of `ui_mutate`, or a check.
//!
//! Two documents take the same steps at the same times. One updates after
//! every step of the clock, the other only after changes and at checks. At
//! each check their styles and display lists must be equal, and every animated
//! value finite.
//!
//! In two cases the documents may part, as they would in Chromium, and the
//! comparison ends:
//!
//! - A step of the clock alone shows or hides an element, by an animated
//!   `display` or at the end of a transition of `display`. The animations
//!   below the element stop and start again in the document that sees it.
//! - An inherited property has a transition below an element with an animation
//!   or a transition. It starts when a sample sees the inherited value change.
//!
//! To seed the corpus, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_motion
//! printf '.a { animation: m 300ms ease-in 2 alternate } .c::after { animation: m 1s steps(2) }\0\x00\x10\x00\x00\x01\x05\x01\x00\x10\x02\x03\x00\x02\xff\xff\x00\x03\x00\x00\x00' > fuzz/corpus/ui_motion/sequence
//! ```

#![no_main]

mod shared {
    pub mod changes;
    pub mod fonts;
    pub mod steps;
}

use std::time::Duration;

use bevy_html_ui::{
    Clock, Document,
    css::{
        PseudoElement, SheetEntry,
        motion::{TransitionProperty, TransitionSpec},
        values::Display,
    },
    dump, html,
    style::ComputedStyle,
};
use libfuzzer_sys::fuzz_target;
use shared::{
    changes::{CLASSES, DOCUMENT, Subject, sheet, sheet_sets},
    fonts::{FONTS, Fonts},
    steps::{sheet_and_steps, steps},
};

/// The most steps that one input takes.
const MAX_STEPS: usize = 48;

/// Animations of most kinds of values, timings and easing functions. Some
/// animate only transforms and opacities, which change only the tables beside
/// the display list's items.
const MOTION: &str = "@keyframes m { from { opacity: 0; width: 2px; color: red; \
    transform: rotate(10deg); box-shadow: 1px 1px red } 40% { z-index: 3; \
    animation-timing-function: steps(3, jump-both); visibility: hidden } \
    to { opacity: 1; width: 50%; color: rgba(0, 0, 255, 0.5); transform: scale(2) translate(3px, 1em); \
    --t: \"m\"; display: inline-block; border-top-left-radius: 30% } } \
    @keyframes n { 50% { font-size: 30px; line-height: 2; background-position: 10% 3px } } \
    @keyframes f { from { opacity: 0.2; transform: rotate(3deg) } to { opacity: 0.8; transform: rotate(40deg) skewX(2deg) } } \
    div { animation: m 700ms cubic-bezier(0.2, -1, 0.8, 2) infinite alternate } \
    section, span, li { animation: f 300ms infinite alternate } \
    p { animation: n 1s linear(0, 1.2, 1) -300ms 2.5 reverse both, m 50ms 1 } \
    li::before { content: \"l\"; animation: m 2s 300ms backwards } \
    .a { transition: opacity 400ms linear, color 1s ease-in -200ms, width 300ms steps(2), \
    display 250ms allow-discrete, visibility 100ms, transform 500ms } \
    .b { transition: all 600ms cubic-bezier(0.3, -1, 0.7, 2) allow-discrete; opacity: 0.4 } \
    .e.a, .f.b, .c.a, .d.f { opacity: 0; width: 7px; color: blue; display: none; \
    visibility: hidden; transform: rotate(30deg) } \
    @starting-style { .b, .d { opacity: 0; color: green } } \
    .d::before { content: \"s\"; transition: color 300ms } .d.a::before { color: red }";

fuzz_target!(|bytes: &[u8]| {
    let Some((css, step_bytes)) = sheet_and_steps(bytes) else {
        return;
    };
    let mut sets = sheet_sets(&css);
    sets[0].insert(0, sheet(MOTION));
    FONTS.with_borrow_mut(|fonts| {
        let mut pair = Pair::new(&sets, fonts);
        for [kind, a, b, c] in steps(step_bytes, MAX_STEPS) {
            match kind % 4 {
                0 => {
                    let amount = (a << 8 | b) as u64 + 1;
                    let unit = [1, 1_000, 3_600_000, 31_536_000_000_000][c % 4];
                    pair.advance(Duration::from_millis(amount * unit), fonts);
                }
                1 => {
                    pair.toggle_class(a, CLASSES[b % CLASSES.len()], c % 2 == 0, fonts);
                    pair.check();
                }
                2 => {
                    if !pair.change([a, b, c, a ^ c], fonts) {
                        pair.check();
                    }
                }
                _ => {
                    pair.update(fonts);
                    pair.check();
                }
            }
        }
        pair.update(fonts);
        pair.check();
    });
});

/// The two documents that take the same steps.
struct Pair<'a> {
    /// Updates after every step of the clock.
    sampled: Subject<'a>,
    /// Updates only after changes and at checks.
    jumped: Subject<'a>,
    clock: Duration,
    /// What [`hidden`] gave for `sampled` after the last step.
    hidden: Vec<bool>,
    /// Whether the documents may differ from here on.
    parted: bool,
}

impl<'a> Pair<'a> {
    fn new(sets: &'a [Vec<SheetEntry>], fonts: &mut Fonts) -> Pair<'a> {
        let subject = || {
            let dom = html::parse(DOCUMENT).expect("the document parses").dom;
            Subject::new(dom, sets, Document::new)
        };
        let mut pair = Pair {
            sampled: subject(),
            jumped: subject(),
            clock: Duration::ZERO,
            hidden: Vec::new(),
            parted: false,
        };
        pair.update(fonts);
        pair.after_change();
        pair
    }

    fn update(&mut self, fonts: &mut Fonts) {
        self.sampled.document.update(&mut fonts.env(0));
        self.jumped.document.update(&mut fonts.env(0));
    }

    /// Notes what the documents show after both took the same change.
    fn after_change(&mut self) {
        self.hidden = hidden(&self.sampled.document);
        self.parted |= inherits_motion(&self.sampled.document);
    }

    /// Moves the clock of both on, and updates only one.
    fn advance(&mut self, by: Duration, fonts: &mut Fonts) {
        self.clock = self.clock.saturating_add(by);
        let time = Clock {
            scene: self.clock,
            real: self.clock,
        };
        self.sampled.document.set_clock(time);
        self.jumped.document.set_clock(time);
        self.sampled.document.update(&mut fonts.env(0));
        let before = std::mem::take(&mut self.hidden);
        self.after_change();
        self.parted |= self.hidden != before;
    }

    /// Toggles `class` on an element of both.
    fn toggle_class(&mut self, element: usize, class: &str, on: bool, fonts: &mut Fonts) {
        for subject in [&mut self.sampled, &mut self.jumped] {
            let dom = subject.document.dom_mut();
            let elements: Vec<_> = dom
                .descendants(dom.root())
                .filter(|&node| dom.tag(node).is_some())
                .collect();
            let node = elements[element % elements.len()];
            let _ = dom.toggle_class(node, class, on);
            subject.document.update(&mut fonts.env(0));
        }
        self.after_change();
    }

    /// Makes a change to both. Returns whether it was one, as
    /// [`Subject::change`] does.
    fn change(&mut self, change: [usize; 4], fonts: &mut Fonts) -> bool {
        let changed = self.sampled.change(change);
        self.jumped.change(change);
        self.update(fonts);
        self.after_change();
        changed
    }

    fn check(&self) {
        check(&self.sampled.document, &self.jumped.document, self.parted);
    }
}

/// Checks that values that animations change are finite.
fn assert_finite(document: &Document) {
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        let styles = std::iter::once(document.style(node))
            .chain(PseudoElement::GENERATED.map(|pseudo| document.pseudo_style(node, pseudo)));
        for style in styles.flatten() {
            assert!(style.rare.opacity.is_finite() && style.font_size.is_finite());
        }
    }
}

/// Whether each node of `document` has `display: none`, in tree order.
fn hidden(document: &Document) -> Vec<bool> {
    let dom = document.dom();
    dom.descendants(dom.root())
        .map(|node| {
            document
                .style(node)
                .is_some_and(|style| style.display == Display::None)
        })
        .collect()
}

/// Whether `specs` transition an inherited property.
fn transitions_inherited(specs: &[TransitionSpec]) -> bool {
    specs.iter().any(|spec| match &spec.property {
        TransitionProperty::All => true,
        TransitionProperty::Longhand(property) => property.inherited(),
        TransitionProperty::Shorthand(shorthand) => shorthand
            .longhands()
            .iter()
            .any(|property| property.inherited()),
        _ => false,
    })
}

/// Whether an element or pseudo-element of `document` transitions an
/// inherited property below an element with an animation or a transition.
fn inherits_motion(document: &Document) -> bool {
    let moves = |style: &ComputedStyle| {
        style.rare.animations.iter().any(|spec| spec.name.is_some())
            || style
                .rare
                .transitions
                .iter()
                .any(|spec| spec.property != TransitionProperty::None)
    };
    let dom = document.dom();
    dom.descendants(dom.root()).any(|node| {
        let Some(style) = document.style(node) else {
            return false;
        };
        let below = std::iter::successors(dom.parent(node), |&up| dom.parent(up))
            .any(|up| document.style(up).is_some_and(moves));
        (below && transitions_inherited(&style.rare.transitions))
            || ((below || moves(style))
                && PseudoElement::GENERATED.iter().any(|&pseudo| {
                    document
                        .pseudo_style(node, pseudo)
                        .is_some_and(|style| transitions_inherited(&style.rare.transitions))
                }))
    })
}

/// Checks that `sampled` has finite values and, unless the two `parted`, the
/// styles and the display list of `jumped`.
fn check(sampled: &Document, jumped: &Document, parted: bool) {
    assert_finite(sampled);
    if parted {
        return;
    }
    let (dom, other) = (sampled.dom(), jumped.dom());
    for (node, same) in dom
        .descendants(dom.root())
        .zip(other.descendants(other.root()))
    {
        assert_eq!(sampled.style(node), jumped.style(same), "{node:?}");
        for pseudo in PseudoElement::GENERATED {
            assert_eq!(
                sampled.pseudo_style(node, pseudo),
                jumped.pseudo_style(same, pseudo),
                "{node:?} {pseudo:?}"
            );
        }
    }
    assert_eq!(dump::display_list(sampled), dump::display_list(jumped));
}
