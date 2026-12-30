//! Random documents, keyframes and timings against simple models.

use super::{VIEWPORT, at, motion_events, number};
use crate::{
    css::PropertyId,
    dump,
    test_support::{LayOut, Random, new_document},
};

/// A random document of animations of many kinds, with random sheets.
fn random_case(random: &mut Random) -> (String, String) {
    let values = [
        ("opacity", ["0", "1", "0.3"]),
        ("width", ["0px", "40px", "13px"]),
        ("color", ["red", "rgba(0, 0, 255, 0.5)", "rgb(0, 200, 0)"]),
        (
            "transform",
            ["none", "rotate(90deg) translate(4px, 2px)", "scale(2)"],
        ),
        ("z-index", ["-2", "5", "0"]),
        ("visibility", ["hidden", "visible", "collapse"]),
        ("border-top-left-radius", ["0px", "20%", "4px 9px"]),
        (
            "box-shadow",
            [
                "none",
                "1px 2px 3px red",
                "inset 0 0 4px blue, 1px 1px green",
            ],
        ),
        ("--c", ["red", "blue", "lime"]),
    ];
    let easings = [
        "linear",
        "ease",
        "steps(3, jump-start)",
        "cubic-bezier(0.3, -0.5, 0.7, 1.5)",
        "linear(0, 0.8 30%, 0.2, 1)",
    ];
    let mut css = String::from("div { height: 4px; background-color: var(--c, gray) } ");
    let mut body = String::new();
    for index in 0..4 {
        let (property, choices) = values[random.below(values.len())];
        let offsets = ["from", "to", "50%", "20%, 80%"];
        css.push_str(&format!("@keyframes k{index} {{ "));
        for _ in 0..1 + random.below(3) {
            let easing = if random.below(2) == 0 {
                format!("animation-timing-function: {};", random.pick(&easings))
            } else {
                String::new()
            };
            css.push_str(&format!(
                "{} {{ {property}: {}; {easing} }} ",
                random.pick(&offsets),
                choices[random.below(3)],
            ));
        }
        css.push_str("} ");
        let duration = ["0s", "100ms", "350ms", "1s"][random.below(4)];
        let delay = ["0s", "-150ms", "200ms"][random.below(3)];
        let count = ["1", "2.5", "infinite", "0"][random.below(4)];
        let direction = ["normal", "reverse", "alternate", "alternate-reverse"][random.below(4)];
        let fill = ["none", "forwards", "backwards", "both"][random.below(4)];
        css.push_str(&format!(
            "#e{index} {{ animation: k{index} {duration} {} {delay} {count} {direction} {fill} }} ",
            random.pick(&easings)
        ));
        let child = if random.below(2) == 0 {
            "<div></div>"
        } else {
            ""
        };
        body.push_str(&format!("<div id=\"e{index}\">{child}</div>"));
    }
    (css, body)
}

#[test]
fn values_after_many_small_clock_steps_equal_those_after_one_step_to_the_same_time() {
    let mut random = Random::new(7);
    for _ in 0..60 {
        let (css, body) = random_case(&mut random);
        let mut stepped = new_document(&css, &body, VIEWPORT);
        let mut jumped = new_document(&css, &body, VIEWPORT);
        stepped.paint();
        jumped.paint();
        let mut ms = 0;
        for _ in 0..5 {
            let target = ms + 1 + random.below(700) as u64;
            while ms < target {
                ms = (ms + 1 + random.below(60) as u64).min(target);
                at(&mut stepped, ms);
                stepped.paint();
            }
            at(&mut jumped, ms);
            jumped.paint();
            let (dom, other) = (stepped.dom(), jumped.dom());
            for (node, same) in dom
                .descendants(dom.root())
                .zip(other.descendants(other.root()))
            {
                assert_eq!(stepped.style(node), jumped.style(same), "{css} at {ms}");
            }
            assert_eq!(
                dump::display_list(&stepped),
                dump::display_list(&jumped),
                "{css} at {ms}"
            );
        }
    }
}

#[test]
fn keyframes_in_any_order_with_shared_and_missing_offsets_give_the_values_of_a_simple_model() {
    let mut random = Random::new(13);
    let offsets = [0, 10, 25, 50, 75, 90, 100];
    for _ in 0..150 {
        // Each keyframe: its offsets in percent and its opacity, if any.
        let mut frames: Vec<(Vec<u32>, Option<f64>)> = Vec::new();
        for _ in 0..1 + random.below(5) {
            let count = 1 + random.below(2);
            let at = (0..count)
                .map(|_| offsets[random.below(offsets.len())])
                .collect();
            let value = (random.below(4) != 0).then(|| random.below(101) as f64 / 100.0);
            frames.push((at, value));
        }
        let mut css = String::from("@keyframes k { ");
        for (at, value) in &frames {
            let selector: Vec<String> = at.iter().map(|offset| format!("{offset}%")).collect();
            let declaration = value.map_or("width: 3px".to_owned(), |v| format!("opacity: {v}"));
            css.push_str(&format!("{} {{ {declaration} }} ", selector.join(", ")));
        }
        css.push_str("} #a { height: 2px; opacity: 0.4; animation: k 1s linear both }");
        // The model: keyframes by offset, the later of one offset winning,
        // the element's own value where 0 % or 100 % has none.
        let mut points: Vec<(f64, f64)> = Vec::new();
        let mut entries: Vec<(u32, usize)> = Vec::new();
        for (index, (at, _)) in frames.iter().enumerate() {
            entries.extend(at.iter().map(|&offset| (offset, index)));
        }
        entries.sort_by_key(|&(offset, _)| offset);
        for (offset, index) in entries {
            let Some(value) = frames[index].1 else {
                continue;
            };
            let offset = f64::from(offset) / 100.0;
            match points.last_mut() {
                Some(last) if last.0 == offset => last.1 = value,
                _ => points.push((offset, value)),
            }
        }
        if points.first().is_none_or(|point| point.0 != 0.0) {
            points.insert(0, (0.0, 0.4));
        }
        if points.last().is_none_or(|point| point.0 != 1.0) {
            points.push((1.0, 0.4));
        }
        let model = |progress: f64| {
            let index = points
                .iter()
                .rposition(|point| point.0 <= progress)
                .unwrap()
                .min(points.len() - 2);
            let ((a, va), (b, vb)) = (points[index], points[index + 1]);
            va + (vb - va) * (progress - a) / (b - a)
        };
        let mut document = new_document(&css, "<div id=\"a\"></div>", VIEWPORT);
        document.paint();
        let mut ms = 0;
        for _ in 0..4 {
            ms += random.below(330) as u64;
            at(&mut document, ms);
            document.paint();
            let progress = (ms.min(1000) as f64) / 1000.0;
            let got = f64::from(number(&document, "a", PropertyId::Opacity));
            let expected = if ms >= 1000 {
                model(1.0)
            } else {
                model(progress)
            };
            assert!(
                (got - expected).abs() < 1e-4,
                "{css} at {ms}: {got} vs {expected}"
            );
        }
    }
}

/// The timing of a random animation, in milliseconds, with its CSS.
struct Timed {
    duration: i64,
    delay: i64,
    /// Twice the count, none for `infinite`.
    halves: Option<i64>,
    css: String,
}

impl Timed {
    fn random(random: &mut Random) -> Timed {
        let duration = [100, 250, 1000][random.below(3)];
        let delay = [-300, -40, 0, 200][random.below(4)];
        let halves = [Some(0), Some(1), Some(2), Some(5), Some(6), None][random.below(6)];
        let count = halves.map_or("infinite".to_owned(), |halves| {
            format!("{}", halves as f64 / 2.0)
        });
        let direction = ["normal", "reverse", "alternate", "alternate-reverse"][random.below(4)];
        let fill = ["none", "forwards", "backwards", "both"][random.below(4)];
        Timed {
            duration,
            delay,
            halves,
            css: format!("k {duration}ms linear {delay}ms {count} {direction} {fill}"),
        }
    }

    /// The phase (0 before, 1 active, 2 after) and iteration at `ms`, as
    /// Web Animations says for a clock that only moves forward.
    fn at(&self, ms: i64) -> (u8, i64) {
        let active = self.halves.map(|halves| self.duration * halves / 2);
        let end = active.map(|active| (self.delay + active).max(0));
        let before = end.map_or(self.delay, |end| self.delay.min(end)).max(0);
        if ms < before {
            return (0, 0);
        }
        if let (Some(active), Some(end)) = (active, end)
            && ms >= (self.delay + active).min(end).max(0)
        {
            return (2, 0);
        }
        (1, (ms - self.delay).div_euclid(self.duration))
    }
}

#[test]
fn animation_events_over_random_clock_steps_small_and_huge_follow_a_simple_model() {
    let mut random = Random::new(14);
    for _ in 0..300 {
        let timed = Timed::random(&mut random);
        let css = format!(
            "@keyframes k {{ to {{ opacity: 0 }} }} #a {{ height: 2px; animation: {} }}",
            timed.css
        );
        let mut document = new_document(&css, "<div id=\"a\"></div>", VIEWPORT);
        document.paint();
        let active = timed.halves.map(|halves| timed.duration * halves / 2);
        let start = (-timed.delay).min(active.unwrap_or(i64::MAX)).max(0);
        let seconds = |ms: i64| format!("{}", (ms as f64 / 1000.0) as f32);
        let mut expected = Vec::new();
        let mut last: Option<(u8, i64)> = None;
        let mut ms = 0;
        for step in 0..12 {
            if step > 0 {
                ms += match random.below(4) {
                    0 => 3_600_000 * (1 + random.below(30)) as i64,
                    1 => random.below(1500) as i64,
                    _ => 1 + random.below(60) as i64,
                };
                at(&mut document, ms as u64);
                document.paint();
            }
            let now = timed.at(ms);
            match (last, now) {
                (None | Some((0, _)), (1, _)) => {
                    expected.push(format!("animationstart a k {}", seconds(start)))
                }
                (None | Some((0, _)), (2, _)) => {
                    expected.push(format!("animationstart a k {}", seconds(start)));
                    expected.push(format!("animationend a k {}", seconds(active.unwrap())));
                }
                (Some((1, turn)), (1, now_turn)) if turn != now_turn => {
                    expected.push(format!(
                        "animationiteration a k {}",
                        seconds(now_turn * timed.duration)
                    ));
                }
                (Some((1, _)), (2, _)) => {
                    expected.push(format!("animationend a k {}", seconds(active.unwrap())))
                }
                _ => {}
            }
            last = Some(now);
            assert_eq!(motion_events(&mut document), expected, "{css} at {ms}");
            expected.clear();
        }
        assert_eq!(
            document.is_animating(),
            last.is_some_and(|(phase, _)| phase != 2),
            "{css}"
        );
    }
}
