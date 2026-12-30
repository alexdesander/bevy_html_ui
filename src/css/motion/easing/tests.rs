use cssparser::Parser;

use super::{Easing, parse_easing};
use crate::{
    css::parsing::Fail,
    limits::{MAX_EASING_STEPS, MAX_LINEAR_STOPS},
};

fn parse(text: &str) -> Easing {
    let mut parser = Parser::new(text);
    let easing = parse_easing(&mut parser).unwrap_or_else(|_| panic!("{text}"));
    assert!(parser.is_exhausted(), "{text}");
    easing
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-5
}

#[test]
fn keyword_curves_are_their_cubic_beziers_and_end_at_0_and_1() {
    for (keyword, curve) in [
        ("ease", "cubic-bezier(0.25, 0.1, 0.25, 1)"),
        ("ease-in", "cubic-bezier(0.42, 0, 1, 1)"),
        ("ease-out", "cubic-bezier(0, 0, 0.58, 1)"),
        ("ease-in-out", "cubic-bezier(0.42, 0, 0.58, 1)"),
    ] {
        let (keyword, curve) = (parse(keyword), parse(curve));
        for step in 0..=20 {
            let progress = f64::from(step) / 20.0;
            assert!(close(
                keyword.at(progress, false),
                curve.at(progress, false)
            ));
        }
        assert!(close(keyword.at(0.0, false), 0.0));
        assert!(close(keyword.at(1.0, false), 1.0));
    }
    assert!(close(parse("linear").at(0.3, false), 0.3));
}

/// By the standard's definition, the curve goes through the points
/// (x(t), y(t)).
#[test]
fn a_cubic_bezier_gives_the_y_of_the_point_at_its_x_also_beyond_0_and_1() {
    let curve = parse("cubic-bezier(0.1, -0.5, 0.9, 1.5)");
    let point = |t: f64| {
        let x = 3.0 * (1.0 - t) * (1.0 - t) * t * 0.1 + 3.0 * (1.0 - t) * t * t * 0.9 + t * t * t;
        let y = 3.0 * (1.0 - t) * (1.0 - t) * t * -0.5 + 3.0 * (1.0 - t) * t * t * 1.5 + t * t * t;
        (x, y)
    };
    for step in 0..=10 {
        let (x, y) = point(f64::from(step) / 10.0);
        assert!(close(curve.at(x, false), y), "{x}: {y}");
    }
    // Within the interval, outputs may be below 0 and above 1.
    assert!(curve.at(0.1, false) < 0.0);
    assert!(curve.at(0.9, false) > 1.0);
    // Before 0 the curve goes on along the tangent at the start, whose slope is
    // y1 / x1. After 1 it goes on along the one at the end, whose slope is
    // (y2 - 1) / (x2 - 1).
    assert!(close(curve.at(-0.5, false), -0.5 * -5.0));
    assert!(close(curve.at(1.5, false), 1.0 + 0.5 * -5.0));
    // If the first control point is at the start, the slope is that towards the
    // second one.
    let flat = parse("cubic-bezier(0, 0, 0.5, 1)");
    assert!(close(flat.at(-1.0, false), -2.0));
    // Where the tangent is vertical, the value stays that of the end.
    let vertical = parse("cubic-bezier(0, 1, 1, 0)");
    assert!(close(vertical.at(-1.0, false), 0.0));
    assert!(close(vertical.at(2.0, false), 1.0));
    // If both control points are on the same end, the slope is 1.
    assert!(close(
        parse("cubic-bezier(0, 0, 0, 0)").at(-0.5, false),
        -0.5
    ));
    assert!(close(parse("cubic-bezier(1, 1, 1, 1)").at(1.5, false), 1.5));
}

/// The values follow the step algorithm of the CSS Easing standard and its
/// figures.
#[test]
fn steps_jump_where_their_position_says_and_the_before_flag_holds_back_a_jump() {
    let at = |text: &str, progress: f64, before: bool| parse(text).at(progress, before);
    assert!(close(at("steps(4)", 0.0, false), 0.0));
    assert!(close(at("steps(4)", 0.24, false), 0.0));
    assert!(close(at("steps(4)", 0.25, false), 0.25));
    assert!(close(at("steps(4)", 0.99, false), 0.75));
    assert!(close(at("steps(4)", 1.0, false), 1.0));
    assert!(close(at("steps(4, jump-start)", 0.0, false), 0.25));
    assert!(close(at("steps(4, start)", 0.0, false), 0.25));
    assert!(close(at("steps(4, jump-start)", 0.0, true), 0.0));
    assert!(close(at("steps(4, jump-start)", 0.5, true), 0.5));
    assert!(close(at("steps(4, jump-start)", 0.5, false), 0.75));
    assert!(close(at("steps(4, jump-start)", 1.0, false), 1.0));
    assert!(close(at("steps(4, jump-none)", 0.0, false), 0.0));
    assert!(close(at("steps(4, jump-none)", 0.25, false), 1.0 / 3.0));
    assert!(close(at("steps(4, jump-none)", 0.99, false), 1.0));
    assert!(close(at("steps(4, jump-both)", 0.0, false), 0.2));
    assert!(close(at("steps(4, jump-both)", 0.99, false), 0.8));
    assert!(close(at("steps(4, jump-both)", 1.0, false), 1.0));
    assert!(close(at("step-start", 0.0, false), 1.0));
    assert!(close(at("step-start", 0.0, true), 0.0));
    assert!(close(at("step-end", 0.999, false), 0.0));
    // Outside of the interval the steps go on, to values below 0 and above 1.
    assert!(close(at("steps(4)", -0.25, true), -0.5));
    assert!(close(at("steps(4)", 1.25, false), 1.25));
}

/// These are examples of the standard. Missing positions are spread between
/// their neighbors, and a position below an earlier one is raised to it.
#[test]
fn linear_fills_in_missing_positions_and_interpolates_between_points() {
    let Easing::LinearFunction(stops) = parse("linear(0, 0.25, 1)") else {
        panic!()
    };
    let inputs: Vec<f32> = stops.iter().map(|stop| stop.input).collect();
    assert_eq!(inputs, [0.0, 0.5, 1.0]);
    let curve = parse("linear(0, 0.25 75%, 1)");
    assert!(close(curve.at(0.375, false), 0.125));
    assert!(close(curve.at(0.875, false), 0.625));
    let raised = parse("linear(0 20%, 0.5 10%, 1)");
    let Easing::LinearFunction(stops) = &raised else {
        panic!()
    };
    assert_eq!(stops[1].input, 0.2);
    // The output jumps where two points have the same input. Before the first
    // point and after the last one, the outer points extrapolate.
    let jump = parse("linear(0, 0 50%, 1 50%, 1)");
    assert!(close(jump.at(0.49, false), 0.0));
    assert!(close(jump.at(0.5, false), 1.0));
    let line = parse("linear(0, 1)");
    assert!(close(line.at(-0.5, false), -0.5));
    assert!(close(line.at(1.5, false), 1.5));
    let two = parse("linear(0 0% 50%, 1)");
    assert!(close(two.at(0.25, false), 0.0));
    assert!(close(two.at(0.75, false), 0.5));
    // Points at the limits of f32 stay finite between them.
    let widest = parse("linear(-1e39, 1e39)");
    assert!(close(widest.at(0.0, false), -f64::from(f32::MAX)));
    assert!(close(widest.at(0.5, false), 0.0));
}

/// Recorded from Chromium 158: paused animations of `letter-spacing`
/// from 0 to 1000px over 100 s, at a negative delay, or at a positive
/// one with `backwards` for the before flag.
#[test]
fn outputs_are_those_chromium_gives() {
    let cases: &[(&str, f64, bool, f64)] = &[
        ("ease", 0.25, false, 408.511),
        ("ease-in-out", 0.5, false, 500.0),
        ("ease-in", 0.3, false, 129.577),
        ("ease-out", 0.7, false, 870.423),
        ("cubic-bezier(0.1, -0.5, 0.9, 1.5)", 0.1, false, -66.0197),
        ("cubic-bezier(0.1, -0.5, 0.9, 1.5)", 0.9, false, 1066.02),
        ("cubic-bezier(.1, 2, .3, -3)", 0.3, false, -328.604),
        ("cubic-bezier(0, 1, 1, 0)", 0.5, false, 500.0),
        ("cubic-bezier(0, 1.5, 1, -0.5)", 0.2, false, 592.133),
        ("steps(4)", 0.25, false, 250.0),
        ("steps(4)", 0.249, false, 0.0),
        ("steps(4, jump-start)", 0.0, false, 250.0),
        ("steps(4, jump-start)", 0.0, true, 0.0),
        ("steps(4, jump-start)", 0.5, false, 750.0),
        ("steps(4, jump-none)", 0.25, false, 333.333),
        ("steps(4, jump-none)", 0.999, false, 1000.0),
        ("steps(4, jump-both)", 0.0, false, 200.0),
        ("steps(4, jump-both)", 0.999, false, 800.0),
        ("steps(4, jump-both)", 0.0, true, 0.0),
        ("step-start", 0.0, false, 1000.0),
        ("step-start", 0.0, true, 0.0),
        ("step-end", 0.999, false, 0.0),
        ("steps(3, start)", 0.4, false, 666.667),
        ("linear(0, 0.25 75%, 1)", 0.375, false, 125.0),
        ("linear(0, 0.25 75%, 1)", 0.875, false, 625.0),
        ("linear(0, 2, -1, 1)", 0.5, false, 500.0),
        ("linear(0 20%, 0.5 10%, 1)", 0.1, false, 500.0),
        ("linear(0 20%, 0.5 10%, 1)", 0.6, false, 750.0),
        ("linear(0, 0 50%, 1 50%, 1)", 0.5, false, 1000.0),
        ("linear(0, 0 50%, 1 50%, 1)", 0.49, false, 0.0),
        ("linear(0.5 25%, 1 75%)", 0.1, false, 350.0),
        ("linear(0.5 25%, 1 75%)", 0.9, false, 1150.0),
        ("linear(0, 1 100%, 0.5 100%)", 0.999, false, 999.0),
        ("linear(0 0% 50%, 1)", 0.75, false, 500.0),
        ("linear(1, 0)", 0.3, false, 700.0),
    ];
    for &(text, progress, before, spacing) in cases {
        let output = parse(text).at(progress, before);
        // Chromium writes six significant digits.
        assert!(
            (output * 1000.0 - spacing).abs() < 6e-3,
            "{text} at {progress}: {output}"
        );
    }
}

#[test]
fn counts_and_points_past_their_limits_are_not_supported() {
    let fail = |text: &str| {
        let mut parser = Parser::new(text);
        parse_easing(&mut parser).err()
    };
    assert!(matches!(
        fail(&format!("steps({})", MAX_EASING_STEPS + 1)),
        Some(Fail::Unsupported(_))
    ));
    assert!(fail(&format!("steps({MAX_EASING_STEPS})")).is_none());
    let points = |count: usize| format!("linear({})", vec!["0"; count].join(", "));
    assert!(fail(&points(MAX_LINEAR_STOPS)).is_none());
    assert!(matches!(
        fail(&points(MAX_LINEAR_STOPS + 1)),
        Some(Fail::Unsupported(_))
    ));
}
