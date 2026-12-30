//! The values between two values.

use crate::{
    css::{
        PropertyId, PropertyValue,
        values::{Color, Length, LengthPercentage, TransformFunction},
    },
    style::animate::interpolate,
    test_support::Random,
};

fn float(random: &mut Random, low: f64, high: f64) -> f64 {
    low + (high - low) * random.below(10_001) as f64 / 10_000.0
}

/// The 2D matrix `[a, b, c, d, e, f]` of a transform list without
/// percentages.
fn matrix_of(functions: &[TransformFunction]) -> [f64; 6] {
    let px = |value: &LengthPercentage| match value {
        LengthPercentage::Length(Length::Px(px)) => f64::from(*px),
        other => panic!("{other:?}"),
    };
    let mut map = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for function in functions {
        let [ia, ib, ic, id, ie, ig] = match function {
            TransformFunction::Translate(x, y) => [1.0, 0.0, 0.0, 1.0, px(x), px(y)],
            TransformFunction::Scale(x, y) => [f64::from(*x), 0.0, 0.0, f64::from(*y), 0.0, 0.0],
            TransformFunction::Rotate(angle) => {
                let (sin, cos) = f64::from(*angle).to_radians().sin_cos();
                [cos, sin, -sin, cos, 0.0, 0.0]
            }
            TransformFunction::Skew(x, y) => {
                let tan = |angle: f32| f64::from(angle).to_radians().tan();
                [1.0, tan(*y), tan(*x), 1.0, 0.0, 0.0]
            }
            TransformFunction::Matrix(matrix) => matrix.map(f64::from),
        };
        let [a, b, c, d, e, f] = map;
        map = [
            a * ia + c * ib,
            b * ia + d * ib,
            a * ic + c * id,
            b * ic + d * id,
            a * ie + c * ig + e,
            b * ie + d * ig + f,
        ];
    }
    map
}

fn random_function(random: &mut Random) -> TransformFunction {
    let px = |random: &mut Random| {
        LengthPercentage::Length(Length::Px(float(random, -50.0, 50.0) as f32))
    };
    match random.below(5) {
        0 => TransformFunction::Translate(px(random), px(random)),
        1 => {
            // Negative and zero scales flip and flatten the matrix.
            let mut scale = || [-2.0, -0.5, 0.0, 0.5, 1.0, 3.0][random.below(6)];
            TransformFunction::Scale(scale(), scale())
        }
        2 => TransformFunction::Rotate(float(random, -720.0, 720.0) as f32),
        3 => TransformFunction::Skew(
            float(random, -60.0, 60.0) as f32,
            float(random, -60.0, 60.0) as f32,
        ),
        _ => TransformFunction::Matrix([0; 6].map(|_| float(random, -3.0, 3.0) as f32)),
    }
}

#[test]
fn transform_lists_that_do_not_match_interpolate_through_a_decomposition_that_gives_both_ends() {
    let mut random = Random::new(11);
    let mut checked = 0;
    while checked < 2_000 {
        let from: Vec<TransformFunction> = (0..1 + random.below(3))
            .map(|_| random_function(&mut random))
            .collect();
        let to: Vec<TransformFunction> = (0..1 + random.below(3))
            .map(|_| random_function(&mut random))
            .collect();
        let (a, b) = (matrix_of(&from), matrix_of(&to));
        // A flattened matrix has no decomposition that gives it back.
        if [a, b]
            .iter()
            .any(|m| (m[0] * m[3] - m[1] * m[2]).abs() < 1e-3)
        {
            continue;
        }
        checked += 1;
        let (from_value, to_value) = (
            PropertyValue::Transform(from.clone().into()),
            PropertyValue::Transform(to.clone().into()),
        );
        for (progress, expected) in [(0.0, a), (1.0, b)] {
            let PropertyValue::Transform(list) =
                interpolate(&PropertyId::Transform, &from_value, &to_value, progress)
            else {
                panic!("not a transform");
            };
            let got = matrix_of(&list);
            for (got, expected) in got.iter().zip(expected) {
                let bound = 1e-3 * expected.abs().max(1.0);
                assert!(
                    (got - expected).abs() <= bound,
                    "{from:?} -> {to:?} at {progress}: {got:?} vs {expected:?}"
                );
            }
        }
        // In between, every value is finite.
        let PropertyValue::Transform(list) = interpolate(
            &PropertyId::Transform,
            &from_value,
            &to_value,
            float(&mut random, -1.0, 2.0),
        ) else {
            panic!("not a transform");
        };
        assert!(matrix_of(&list).iter().all(|value| value.is_finite()));
    }
}

#[test]
fn numbers_lengths_and_colors_interpolate_between_their_ends_and_clamp_where_they_must() {
    let mut random = Random::new(12);
    for _ in 0..2_000 {
        let progress = float(&mut random, -0.5, 1.5);
        let (a, b) = (
            float(&mut random, -100.0, 100.0),
            float(&mut random, -100.0, 100.0),
        );
        let expected = a + (b - a) * progress;
        // A length mixed with a percentage is a calc() of both parts.
        let PropertyValue::LengthPercentage(LengthPercentage::Calc(calc)) = interpolate(
            &PropertyId::MarginTop,
            &PropertyValue::LengthPercentage(LengthPercentage::Length(Length::Px(a as f32))),
            &PropertyValue::LengthPercentage(LengthPercentage::Percentage(b as f32)),
            progress.clamp(0.01, 0.99),
        ) else {
            panic!("not a calc()");
        };
        let mixed = progress.clamp(0.01, 0.99);
        assert!(
            (f64::from(calc.px) - a * (1.0 - mixed)).abs() < 1e-3,
            "{calc:?}"
        );
        assert!(
            (f64::from(calc.percentage) - b * mixed).abs() < 1e-3,
            "{calc:?}"
        );
        // Opacity and padding never go below 0; a margin does.
        let numbers = [(PropertyId::Opacity, true), (PropertyId::FlexGrow, true)];
        for (property, positive) in numbers {
            let PropertyValue::Number(got) = interpolate(
                &property,
                &PropertyValue::Number(a.abs() as f32),
                &PropertyValue::Number(b.abs() as f32),
                progress,
            ) else {
                panic!("not a number");
            };
            let expected = a.abs() + (b.abs() - a.abs()) * progress;
            let expected = if positive {
                expected.max(0.0)
            } else {
                expected
            };
            assert!(
                (f64::from(got) - expected).abs() < 1e-3,
                "{got} vs {expected}"
            );
        }
        let px = |value: f64| {
            PropertyValue::LengthPercentage(LengthPercentage::Length(Length::Px(value as f32)))
        };
        for (property, floor) in [
            (PropertyId::PaddingTop, true),
            (PropertyId::MarginTop, false),
        ] {
            let PropertyValue::LengthPercentage(LengthPercentage::Length(Length::Px(got))) =
                interpolate(&property, &px(a), &px(b), progress)
            else {
                panic!("not a length");
            };
            let expected = if floor { expected.max(0.0) } else { expected };
            assert!(
                (f64::from(got) - expected).abs() < 1e-3,
                "{got} vs {expected}"
            );
        }
        // Integers round halves up.
        let (low, high) = (random.below(41) as i32 - 20, random.below(41) as i32 - 20);
        let PropertyValue::Integer(order) = interpolate(
            &PropertyId::Order,
            &PropertyValue::Integer(low),
            &PropertyValue::Integer(high),
            progress,
        ) else {
            panic!("not an integer");
        };
        let exact = f64::from(low) + f64::from(high - low) * progress;
        assert!((f64::from(order) - exact) <= 0.5 && (exact - f64::from(order)) < 0.5);
        // Colors: premultiplied, so a transparent end takes the other's
        // channels, and each end comes back exactly.
        let mut channel = || random.below(256) as u8;
        let from = Color::Rgba {
            r: channel(),
            g: channel(),
            b: channel(),
            a: channel(),
        };
        let to = Color::Rgba {
            r: channel(),
            g: channel(),
            b: channel(),
            a: channel(),
        };
        let color = |progress: f64, from: Color, to: Color| match interpolate(
            &PropertyId::Color,
            &PropertyValue::Color(from),
            &PropertyValue::Color(to),
            progress,
        ) {
            PropertyValue::Color(color) => color,
            other => panic!("{other:?}"),
        };
        let visible = |color: Color| match color {
            Color::Rgba { a, .. } => a > 0,
            Color::CurrentColor => true,
        };
        if visible(from) {
            assert_eq!(color(0.0, from, to), from);
        }
        if visible(to) {
            assert_eq!(color(1.0, from, to), to);
        }
        if let (Color::Rgba { r, g, b, a }, true) = (to, visible(to)) {
            let Color::Rgba {
                r: rr,
                g: gg,
                b: bb,
                a: aa,
            } = color(0.5, Color::TRANSPARENT, to)
            else {
                panic!("not a color");
            };
            assert_eq!((rr, gg, bb), (r, g, b), "{to:?}");
            assert!(aa.abs_diff(a / 2) <= 1);
        }
    }
}

#[test]
fn caret_and_accent_colors_interpolate_as_colors_and_flip_from_auto() {
    let red = Color::Rgba {
        r: 200,
        g: 0,
        b: 0,
        a: 255,
    };
    let blue = Color::Rgba {
        r: 0,
        g: 0,
        b: 200,
        a: 255,
    };
    let half = Color::Rgba {
        r: 100,
        g: 0,
        b: 100,
        a: 255,
    };
    let caret = |value| PropertyValue::CaretColor(value);
    let accent = |value| PropertyValue::AccentColor(value);
    let property = PropertyId::CaretColor;
    assert_eq!(
        interpolate(&property, &caret(Some(red)), &caret(Some(blue)), 0.5),
        caret(Some(half))
    );
    assert_eq!(
        interpolate(&property, &caret(None), &caret(Some(blue)), 0.4),
        caret(None)
    );
    let property = PropertyId::AccentColor;
    assert_eq!(
        interpolate(&property, &accent(Some(red)), &accent(Some(blue)), 0.5),
        accent(Some(half))
    );
    assert_eq!(
        interpolate(&property, &accent(Some(red)), &accent(None), 0.6),
        accent(None)
    );
}
