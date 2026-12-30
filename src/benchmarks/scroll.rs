//! Scrolling a container that holds the document of 1,000 elements with text.

use std::time::{Duration, Instant};

use super::{documents::*, limits::*, measure::*};
use crate::{Clock, Document, ScrollBehavior, Work, test_support::TestFonts};

/// Measures scrolling, up to the changed encoding.
///
/// - A scroll step of 40 px from Rust, and a frame of a smooth scroll. Both
///   only move transforms.
/// - The first hit test after a scroll step, without a limit. It has to find
///   again where everything is.
#[test]
#[ignore]
fn the_scroll_benchmark_meets_the_performance_targets() {
    let (css, body) = text_benchmark();
    let css = format!("{css} body {{ margin: 0 }} #s {{ overflow: auto; height: 600px }}");
    let source = page(&format!("<div id=s>{body}</div>"));
    let mut fonts = TestFonts::ahem();
    let mut document = updated_document(&source, &css, &mut fonts);
    let scroller = document.dom().element_by_id("s").unwrap();
    let (_, range) = document.scroll_range(scroller).unwrap();
    assert!(range > 8_000.0, "the scroller scrolls {range} px");
    // From the middle, where every step moves.
    document.scroll_to(scroller, 0.0, range / 2.0);
    document.update(&mut fonts.env());

    let mut encoding = Encoding::new(&document);
    let work = *document.work();
    let mut step = 40.0;
    let mut steps: Vec<Duration> = (0..200)
        .map(|index| {
            if index % 50 == 49 {
                step = -step;
            }
            let begin = Instant::now();
            document.scroll_by(scroller, 0.0, step);
            document.update(&mut fonts.env());
            assert!(encoding.patch(&document), "a scroll step was encoded whole");
            begin.elapsed()
        })
        .collect();
    let scrolled = median(&mut steps);
    check_only_scrolled("a scroll step", &document, work);
    encoding.check(&document);

    let mut hit_tests: Vec<Duration> = (0..50)
        .map(|_| {
            document.scroll_by(scroller, 0.0, step);
            document.update(&mut fonts.env());
            let begin = Instant::now();
            std::hint::black_box(document.hit_test(400.0, 300.0));
            begin.elapsed()
        })
        .collect();
    let hit_test = median(&mut hit_tests);

    // Frames of 1 ms. Every 50 frames, the scroll gets a new target.
    encoding.rebuild(&document);
    let work = *document.work();
    let (mut real, mut distance) = (Duration::ZERO, 2_000.0);
    let mut frames: Vec<Duration> = (0..200)
        .map(|index| {
            if index % 50 == 0 {
                distance = -distance;
                document.scroll_by_with(scroller, 0.0, distance, ScrollBehavior::Smooth);
            }
            real += Duration::from_millis(1);
            let begin = Instant::now();
            document.set_clock(Clock {
                scene: Duration::ZERO,
                real,
            });
            document.update(&mut fonts.env());
            assert!(encoding.patch(&document), "a glide frame was encoded whole");
            begin.elapsed()
        })
        .collect();
    let glided = median(&mut frames);
    check_only_scrolled("a glide frame", &document, work);
    encoding.check(&document);

    println!(
        "scroll step: {scrolled:.1?} (median of 200, up to {}; no styling, layout or items painted)",
        if cfg!(feature = "plugin") {
            "the patched encoding"
        } else {
            "the display list"
        }
    );
    println!("first hit test after a scroll step: {hit_test:.1?} (median of 50)");
    println!("glide frame: {glided:.1?} (median of 200, as a scroll step)");
    assert!(
        scrolled <= SCROLL_STEP,
        "a scroll step took {scrolled:?}, more than {SCROLL_STEP:?}"
    );
    assert!(
        glided <= SCROLL_STEP,
        "a glide frame took {glided:?}, more than {SCROLL_STEP:?}"
    );
}

/// Checks that the 200 updates since `before` only moved transforms.
fn check_only_scrolled(what: &str, document: &Document, before: Work) {
    let work = *document.work() - before;
    assert_eq!(
        (work.styled, work.laid_out, work.painted, work.scrolled),
        (0, 0, 0, 200),
        "{what} did more than move transforms"
    );
}
