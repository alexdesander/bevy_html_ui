//! The number of running animations, and extreme times and counts.

use std::time::Duration;

use super::{VIEWPORT, at, motion_events, width};
use crate::{
    Clock,
    limits::MAX_ANIMATIONS,
    test_support::{LayOut, new_document},
};

#[test]
fn animations_past_the_limit_do_not_start_and_say_so_once() {
    let body = "<b></b>".repeat(MAX_ANIMATIONS / 2 + 10);
    let mut document = new_document(
        "@keyframes k { to { opacity: 0 } } b { animation: k 1s, k 2s, k 3s }",
        &body,
        VIEWPORT,
    );
    let diagnostics = document.update_styles();
    let said = diagnostics
        .iter()
        .filter(|d| d.diagnostic.message.contains("animations at once"))
        .count();
    assert_eq!(said, 1);
}

#[test]
fn exactly_the_animations_up_to_the_limit_run() {
    let body = "<b></b>".repeat(MAX_ANIMATIONS + 5);
    let mut document = new_document(
        "@keyframes k { to { opacity: 0 } } b { animation: k 1s linear }",
        &body,
        VIEWPORT,
    );
    document.update_styles();
    at(&mut document, 500);
    document.update_styles();
    let dom = document.dom();
    let halfway = dom
        .descendants(dom.root())
        .filter(|&node| {
            document
                .style(node)
                .is_some_and(|style| style.rare.opacity == 0.5)
        })
        .count();
    assert_eq!(halfway, MAX_ANIMATIONS);
}

/// Times and counts far past any real use (CSS clamps `1e39s` to the
/// largest `f32`), sampled over clock jumps of centuries: each sample costs
/// one, sends at most one event of a kind, and gives a finite value; those
/// that ended do no work later.
#[test]
fn extreme_times_counts_and_clock_jumps_give_finite_values_in_one_sample_each() {
    // (animation, width at 500 ms, at an hour and at 31,710 years and
    // 250 ms where a number, whether it runs after that)
    let cases: [(&str, [Option<f32>; 3], bool); 12] = [
        ("1e30s linear", [Some(0.0); 3], true),
        ("1e39s linear", [Some(0.0); 3], true),
        ("1e-30s linear 1e30", [None, Some(50.0), Some(50.0)], false),
        ("1e-30s linear infinite", [None; 3], true),
        ("1s -1e30s linear forwards", [Some(100.0); 3], false),
        ("1s -1e30s linear", [Some(50.0); 3], false),
        ("1s -1e39s linear both 1e39 alternate", [None; 3], false),
        (
            "1s linear 1e30 alternate",
            [Some(50.0), Some(0.0), Some(25.0)],
            true,
        ),
        ("1e30s 1e30s linear 1e30 both", [Some(0.0); 3], true),
        (
            "1s steps(65536)",
            [Some(50.0), Some(50.0), Some(50.0)],
            false,
        ),
        (
            "1s steps(65536, jump-none)",
            [Some(50.000763), Some(50.0), Some(50.0)],
            false,
        ),
        // One step too many: the declaration is left out.
        ("1s steps(65537)", [Some(50.0); 3], false),
    ];
    for (animation, widths, runs) in cases {
        let mut document = new_document(
            &format!(
                "@keyframes k {{ from {{ width: 0 }} to {{ width: 100px }} }} \
                 #a {{ width: 50px; height: 5px; animation: k {animation} }}"
            ),
            "<div id=\"a\"></div>",
            VIEWPORT,
        );
        document.paint();
        let times = [500, 3_600_000, 1_000_000_000_000_250];
        for (ms, expected) in times.into_iter().zip(widths) {
            let before = *document.work();
            at(&mut document, ms);
            document.paint();
            assert!(
                (*document.work() - before).animated <= 1,
                "{animation} at {ms}"
            );
            let found = width(&document, "a");
            assert!(found.is_finite() && (0.0..=100.0).contains(&found));
            if let Some(expected) = expected {
                assert!(
                    (found - expected).abs() < 1e-4,
                    "{animation} at {ms}: {found}"
                );
            }
            let mut kinds: Vec<String> = motion_events(&mut document)
                .iter()
                .map(|event| event.split(' ').next().unwrap().to_owned())
                .collect();
            let count = kinds.len();
            kinds.dedup();
            assert_eq!(kinds.len(), count, "{animation} at {ms}");
        }
        assert_eq!(document.is_animating(), runs, "{animation}");
        // The farthest clock there is.
        let done = *document.work();
        document.set_clock(Clock {
            scene: Duration::MAX,
            real: Duration::MAX,
        });
        document.paint();
        assert!(width(&document, "a").is_finite());
        if !runs {
            assert_eq!(*document.work(), done, "{animation}");
        }
    }
}
