//! `@keyframes`.

use super::*;
use crate::limits::MAX_KEYFRAMES;

fn keyframes(rule: &Rule) -> &KeyframesRule {
    match rule {
        Rule::Keyframes(keyframes) => keyframes,
        _ => panic!("{rule:?}"),
    }
}

/// Each keyframe as its offsets and its declarations' properties.
fn frames(rule: &KeyframesRule) -> Vec<(Vec<f32>, Vec<&str>)> {
    rule.frames
        .iter()
        .map(|frame| {
            let names = frame.declarations.declarations.iter();
            (
                frame.offsets.clone(),
                names.map(|d| d.property.name()).collect(),
            )
        })
        .collect()
}

#[test]
fn keyframes_keep_their_offsets_and_the_declarations_that_animate() {
    let (rules, diagnostics) = parse(
        "@keyframes spin { from { opacity: 0 } 50%, 75% { margin: 1px; color: var(--c) } \
         TO { position: absolute; display: none } }\n\
         @-webkit-keyframes \"a b\" { 0% { top: 0 } 100.0% { top: 1px } }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(outline(&rules), ["@keyframes spin", "@keyframes a b"]);
    let spin = keyframes(&rules[0]);
    assert_eq!(
        frames(spin),
        [
            (vec![0.0], vec!["opacity"]),
            (
                vec![0.5, 0.75],
                vec![
                    "margin-top",
                    "margin-right",
                    "margin-bottom",
                    "margin-left",
                    "color"
                ]
            ),
            (vec![1.0], vec!["position", "display"]),
        ]
    );
    assert_eq!(spin.location, Location::START);
    assert_eq!(frames(keyframes(&rules[1])).len(), 2);
}

/// Chromium 158 ignores `!important` declarations and those of
/// transitions and animations in keyframes, and still animates
/// `position` and `display` (recorded with a 0 s animation that fills
/// forwards).
#[test]
fn keyframes_drop_important_and_motion_declarations_and_take_their_easing() {
    let (rules, diagnostics) = parse(
        "@keyframes k { 10% { color: red !important; transition-duration: 1s; \
         animation-delay: 2s; animation-timing-function: steps(2), linear; top: 0 } }",
    );
    let k = keyframes(&rules[0]);
    assert_eq!(frames(k), [(vec![0.1], vec!["top"])]);
    assert_eq!(
        k.frames[0].easing,
        Some(Easing::Steps(2, crate::css::motion::StepPosition::End))
    );
    assert_eq!(
        messages(&diagnostics),
        [
            "`!important` is ignored in `@keyframes`: `color` is left out",
            "`transition-duration` cannot be animated: it is ignored in `@keyframes`",
            "`animation-delay` cannot be animated: it is ignored in `@keyframes`",
        ]
    );
    // Recorded: the shorthand's easing function is ignored too.
    let (rules, diagnostics) = parse("@keyframes k { to { animation: 1s steps(1); top: 0 } }");
    let k = keyframes(&rules[0]);
    assert_eq!(frames(k), [(vec![1.0], vec!["top"])]);
    assert_eq!(k.frames[0].easing, None);
    assert_eq!(
        messages(&diagnostics),
        ["`animation` cannot be animated: it is ignored in `@keyframes`"]
    );
}

#[test]
fn invalid_keyframe_selectors_and_names_drop_their_keyframe_or_rule() {
    let (rules, diagnostics) = parse(
        "@keyframes k { from { top: 0 } 101% { top: 1px } -1%, to { top: 2px } 10px { top: 3px } \
         50% { top: 4px } @media all { to { top: 5px } } }\n\
         @keyframes none { } @keyframes 1bad { } @keyframes a b { } @keyframes { } \
         @keyframes initial { } p { top: 0 }",
    );
    assert_eq!(outline(&rules), ["@keyframes k", "top"]);
    assert_eq!(
        frames(keyframes(&rules[0])),
        [(vec![0.0], vec!["top"]), (vec![0.5], vec!["top"])]
    );
    assert_eq!(
        messages(&diagnostics),
        [
            "invalid keyframe selector: the keyframe is left out",
            "invalid keyframe selector: the keyframe is left out",
            "invalid keyframe selector: the keyframe is left out",
            "at-rules are not allowed in `@keyframes`",
            "invalid name of `@keyframes`: the rule is left out",
            "invalid name of `@keyframes`: the rule is left out",
            "invalid name of `@keyframes`: the rule is left out",
            "invalid name of `@keyframes`: the rule is left out",
            "invalid name of `@keyframes`: the rule is left out",
        ]
    );
}

/// Chromium 158 leaves out the keyframe after a `;` (recorded).
#[test]
fn a_semicolon_in_keyframes_leaves_out_the_keyframe_it_starts() {
    let (rules, diagnostics) =
        parse("@keyframes k { from { top: 0 }; 50% { top: 1px } to { top: 2px } ; }");
    assert_eq!(
        frames(keyframes(&rules[0])),
        [(vec![0.0], vec!["top"]), (vec![1.0], vec!["top"])]
    );
    assert_eq!(
        messages(&diagnostics),
        ["invalid keyframe selector: the keyframe is left out"]
    );
}

#[test]
fn keyframes_past_the_limit_are_left_out_with_one_diagnostic() {
    let frames_css = |count: usize| {
        let frames: String = (0..count).map(|_| "50% { top: 0 } ").collect();
        format!("@keyframes k {{ {frames} }}")
    };
    let (rules, diagnostics) = parse(&frames_css(MAX_KEYFRAMES));
    assert!(diagnostics.is_empty());
    assert_eq!(keyframes(&rules[0]).frames.len(), MAX_KEYFRAMES);
    let (rules, diagnostics) = parse(&frames_css(MAX_KEYFRAMES + 3));
    assert_eq!(keyframes(&rules[0]).frames.len(), MAX_KEYFRAMES);
    assert_eq!(
        messages(&diagnostics),
        [format!(
            "a `@keyframes` holds at most {MAX_KEYFRAMES} keyframes: the rest is left out"
        )]
    );
}
