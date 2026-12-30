//! The pointer moving over the document of 1,000 elements with text.

use std::time::{Duration, Instant};

use super::{documents::*, limits::*, measure::*};
use crate::{Document, ElementState, Formatters, Input, test_support::TestFonts};

/// Measures the pointer over the text document, which also has a rule for
/// `p:hover`.
///
/// - A move from one paragraph to its sibling, up to the display list. It
///   styles only the two paragraphs and their children.
/// - A move inside a paragraph. It does no work.
#[test]
#[ignore]
fn the_hover_benchmark_meets_the_performance_targets() {
    let (css, body) = text_benchmark();
    let css = format!("{css}\np:hover {{ background: #cde }}");
    let mut document = unbound_document(&page(&body), &css);
    let mut fonts = TestFonts::ahem();
    document.update(&mut fonts.env());
    let dom = document.dom();
    let paragraphs: Vec<_> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("p"))
        .collect();
    let (first, second) = (paragraphs[10], paragraphs[11]);
    assert_eq!(dom.next_sibling(first), Some(second));
    let points = [center(&document, first), center(&document, second)];
    let formatters = Formatters::new();
    let move_to = |document: &mut Document, (x, y): (f32, f32)| {
        send(
            document,
            Input::PointerMove { x, y },
            &NoSources,
            &formatters,
        );
    };

    move_to(&mut document, points[0]);
    document.update(&mut fonts.env());
    let styled = document.work().styled;
    let mut changes: Vec<Duration> = (0..400)
        .map(|round| {
            let begin = Instant::now();
            move_to(&mut document, points[(round + 1) % 2]);
            document.update(&mut fonts.env());
            let elapsed = begin.elapsed();
            document.take_events();
            elapsed
        })
        .collect();
    // The two paragraphs, and the `b` in each, whose parent's style changed.
    assert_eq!(
        document.work().styled - styled,
        1600,
        "a move restyled more than the two paragraphs and their children"
    );
    assert!(document.dom().state(first).contains(ElementState::HOVER));
    let change = median(&mut changes);

    let work = *document.work();
    let (x, y) = points[0];
    let mut still: Vec<Duration> = (0..1000)
        .map(|round| {
            let begin = Instant::now();
            move_to(&mut document, (x + (round % 2) as f32, y));
            let elapsed = begin.elapsed();
            if round % 100 == 99 {
                document.take_events();
            }
            elapsed
        })
        .collect();
    document.update(&mut fonts.env());
    assert_eq!(
        *document.work(),
        work,
        "a move that changes nothing did work"
    );
    let still = median(&mut still);

    println!("hover benchmark: the text benchmark with `p:hover`");
    println!("hover change: {change:.1?} (median of 400, up to the display list)");
    println!("pointer move, nothing changes: {still:.2?} (median of 1,000)");
    assert!(
        change <= HOVER_CHANGE,
        "a hover change took {change:?}, more than {HOVER_CHANGE:?}"
    );
    assert!(
        still <= STILL_MOVE,
        "a pointer move that changes nothing took {still:?}, more than {STILL_MOVE:?}"
    );
}
