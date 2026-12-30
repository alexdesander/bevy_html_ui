//! A changed document equals one that is built anew.
//!
//! An input is a style sheet and a sequence of changes to a small document
//! ([`sheet_and_steps`]). Each step is a change of [`Subject::change`] or a
//! check, and also sets or clears the debug highlight.
//!
//! A check updates the document and builds another one from a clone of its
//! tree, with the same sheets, viewport, fonts and highlight. Both must have
//! the same styles, boxes and display list, the same box model and matched
//! rules of the highlighted element, and the same elements and cursor at a few
//! points.
//!
//! The size of an input and the number of its steps have a limit, so that one
//! input takes well under a second.
//!
//! To seed the corpus, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_mutate
//! printf '.a { display: flex; order: 2 } .b { color: red; text-decoration: underline } p + .c { position: absolute; top: 1vh } li:first-child { display: inline-block } [data-x] { display: none } .d:hover { padding: 3px } @media (max-width: 300px) { .e { display: none } } .f { --w: 4px; width: var(--w) }\0\x00\x01\x02\x03\x05\x03\x01\x00\x0b\x00\x00\x00\x02\x04\x08\x00\x07\x05\x03\x01\x09\x01\x00\x00\x0b\x00\x00\x00\x04\x06\x02\x00\x0a\x01\x00\x00\x0b\x00\x00\x00' > fuzz/corpus/ui_mutate/sequence
//! ```

#![no_main]

mod shared {
    pub mod changes;
    pub mod fonts;
    pub mod rebuild;
    pub mod steps;
}

use bevy_html_ui::{Document, css::PseudoElement, dump, html};
use libfuzzer_sys::fuzz_target;
use shared::{
    changes::{DOCUMENT, Subject},
    fonts::{FONTS, Fonts},
    rebuild::{assert_same_styles, fail_loading_images, rebuilt, sheet_sets_without_transitions},
    steps::{sheet_and_steps, steps},
};

/// The most changes that one input makes.
const MAX_CHANGES: usize = 48;

fuzz_target!(|bytes: &[u8]| {
    let Some((css, changes)) = sheet_and_steps(bytes) else {
        return;
    };
    let sets = sheet_sets_without_transitions(&css);
    let dom = html::parse(DOCUMENT).expect("the document parses").dom;
    let mut subject = Subject::new(dom, &sets, Document::new);
    FONTS.with_borrow_mut(|fonts| {
        subject.document.update(&mut fonts.env(0));
        for change in steps(changes, MAX_CHANGES) {
            highlight(&mut subject.document, change);
            if !subject.change(change) {
                check(&mut subject, fonts);
            }
        }
        check(&mut subject, fonts);
    });
});

/// Highlights an element or a pseudo-element for debugging, or nothing.
fn highlight(document: &mut Document, [_, a, b, c]: [usize; 4]) {
    let dom = document.dom();
    let elements: Vec<_> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    let element = elements.get(a % elements.len().max(1)).copied();
    let pseudo = match b % 8 {
        0 => Some(PseudoElement::Before),
        1 => Some(PseudoElement::After),
        _ => None,
    };
    document.set_debug_highlight(
        element
            .filter(|_| c % 4 != 0)
            .map(|element| (element, pseudo)),
    );
}

/// Updates the document and compares it with one that is built anew.
fn check(subject: &mut Subject, fonts: &mut Fonts) {
    let mut env = fonts.env(subject.generation);
    subject.document.update(&mut env);
    fail_loading_images(&mut subject.document);
    subject.document.update(&mut env);

    let mut fresh = rebuilt(subject);
    let document = &subject.document;
    assert_eq!(fresh.images().count(), document.images().count());
    for image in fresh.images() {
        assert!(
            document.images().any(|old| old.source == image.source),
            "both documents use the same images"
        );
    }
    fresh.set_debug_highlight(document.debug_highlight());
    fresh.update(&mut env);

    if let Some((node, pseudo)) = document.debug_highlight() {
        assert_eq!(
            document.box_model(node, pseudo),
            fresh.box_model(node, pseudo)
        );
        assert_eq!(
            document.matched_rules(node, pseudo),
            fresh.matched_rules(node, pseudo)
        );
    }
    assert_same_styles(document, &fresh, |_| false);
    assert_eq!(dump::boxes(document), dump::boxes(&fresh));
    assert_eq!(dump::display_list(document), dump::display_list(&fresh));
    for (x, y) in [(5.0, 5.0), (30.0, 12.0), (100.0, 40.0)] {
        assert_eq!(document.elements_at(x, y), fresh.elements_at(x, y));
        assert_eq!(document.hit_test(x, y), fresh.hit_test(x, y));
        assert_eq!(document.cursor_at(x, y), fresh.cursor_at(x, y));
    }
}
