use std::path::Path;

use serde_json::{Value, json};

use crate::{
    case_files::read,
    shared::{self, InputStep, STEPS, fixture_header, input_steps, sidecar},
    step_lines::step_lines,
};

#[test]
fn recorded_steps_read_back_as_the_tests_read_them() {
    let load = json!({
        "events": [["focus", [0, 1, 1]], ["focusin", [0, 1, 1]]],
        "hover": [], "active": [], "focus": [[0, 1, 1]], "focusVisible": [[0, 1, 1]],
        "focusWithin": [[0], [0, 1], [0, 1, 1]], "activeElement": [0, 1, 1],
        "offsets": [], "at": null, "points": [], "props": [],
    });
    let wheel = json!({
        "events": [["wheel", [0, 1, 1, 0]], ["scroll", "document"], ["blur", "window"]],
        "hover": [[0], [0, 1]], "active": [[0]], "focus": [], "focusVisible": [],
        "focusWithin": [], "activeElement": null,
        "offsets": [["viewport", 0, 40.5], [[0, 1, 1], -0.0, 1e-7]], "at": [[0, 1, 1, 0], [0]],
        "points": [[[0, 1], [0]], []],
        "props": [],
    });
    let step = InputStep::parse("wheel 5 6 0 40").unwrap();
    let text = format!(
        "{}\nhtml\n{STEPS}\n{}{}",
        fixture_header("1"),
        step_lines(None, &load, &[]).unwrap(),
        step_lines(Some(&step), &wheel, &[[5.0, -0.0], [1.5, 2.0]]).unwrap()
    );
    assert!(text.contains("\n  :active\n"), "{text}");
    let fixture = shared::Fixture::parse(&text).unwrap();
    let target = |path: &[usize]| shared::EventTarget::Element(path.to_vec());
    let event = |kind: &str, target| shared::RecordedEvent {
        data: None,
        composing: None,
        kind: kind.to_owned(),
        target,
        motion: None,
    };
    assert_eq!(
        fixture.steps,
        [
            shared::StepRecord {
                step: None,
                events: vec![
                    event("focus", target(&[0, 1, 1])),
                    event("focusin", target(&[0, 1, 1]))
                ],
                hover: vec![],
                active: vec![],
                focus: vec![vec![0, 1, 1]],
                focus_visible: vec![vec![0, 1, 1]],
                focus_within: vec![vec![0], vec![0, 1], vec![0, 1, 1]],
                active_element: Some(vec![0, 1, 1]),
                offsets: vec![],
                at: None,
                points: vec![],
                props: vec![],
                checked: vec![],
                disabled: vec![],
                enabled: vec![],
                placeholder_shown: vec![],
                indeterminate: vec![],
                read_write: vec![],
                open: vec![],
                controls: vec![],
            },
            shared::StepRecord {
                step: Some(step),
                events: vec![
                    event("wheel", target(&[0, 1, 1, 0])),
                    event("scroll", shared::EventTarget::Document),
                    event("blur", shared::EventTarget::Window),
                ],
                hover: vec![vec![0], vec![0, 1]],
                active: vec![vec![0]],
                focus: vec![],
                focus_visible: vec![],
                focus_within: vec![],
                active_element: None,
                offsets: vec![
                    shared::ScrollOffset {
                        element: None,
                        x: 0.0,
                        y: 40.5
                    },
                    shared::ScrollOffset {
                        element: Some(vec![0, 1, 1]),
                        x: 0.0,
                        y: 1e-7
                    },
                ],
                at: Some(vec![vec![0, 1, 1, 0], vec![0]]),
                points: vec![
                    shared::FixturePoint {
                        x: 5.0,
                        y: 0.0,
                        elements: vec![vec![0, 1], vec![0]],
                    },
                    shared::FixturePoint {
                        x: 1.5,
                        y: 2.0,
                        elements: vec![],
                    },
                ],
                props: vec![],
                checked: vec![],
                disabled: vec![],
                enabled: vec![],
                placeholder_shown: vec![],
                indeterminate: vec![],
                read_write: vec![],
                open: vec![],
                controls: vec![],
            },
        ]
    );
    let outside = json!({ "events": [["click", null]] });
    assert_eq!(
        step_lines(None, &outside, &[]).unwrap_err(),
        "`click` went outside the tree"
    );
    for bad in [
        "  event click",
        "  :hover 0/x",
        "  offset viewport 1",
        "  offset viewport 1 inf",
        "  unknown 1",
        "  point 1 2",
        "  point 1: 0",
        "- jump 1 2",
        "no indent",
    ] {
        let text = format!("{}\nhtml\n{STEPS}\n- load\n{bad}\n", fixture_header("1"));
        assert!(shared::Fixture::parse(&text).is_err(), "{bad}");
    }
    let before_any = format!("{}\nhtml\n{STEPS}\n  :hover\n", fixture_header("1"));
    assert!(shared::Fixture::parse(&before_any).is_err());
}

#[test]
fn composition_events_read_back_with_their_data_and_malformed_ones_are_refused() {
    let block = json!({
        "events": [
            ["compositionstart", [0, 1], null, { "data": "", "isComposing": false }],
            ["compositionupdate", [0, 1], null, { "data": "a \"data \\ か", "isComposing": false }],
            ["input", [0, 1], null, { "data": " isComposing false data ", "isComposing": true }],
            ["input", [0, 1], null, { "data": null, "isComposing": false }],
            ["input", [0, 1], null, null],
            ["compositionend", [0, 1], null, { "data": "null", "isComposing": false }],
        ],
        "hover": [], "active": [], "focus": [], "focusVisible": [],
        "focusWithin": [], "activeElement": null,
        "offsets": [], "at": null, "points": [], "props": [],
    });
    let lines = step_lines(None, &block, &[]).unwrap();
    let text = format!("{}\nhtml\n{STEPS}\n{lines}", fixture_header("1"));
    let fixture = shared::Fixture::parse(&text).unwrap();
    let events: Vec<_> = fixture.steps[0]
        .events
        .iter()
        .map(|event| (&*event.kind, event.data.as_deref(), event.composing))
        .collect();
    assert_eq!(
        events,
        [
            ("compositionstart", Some(""), None),
            ("compositionupdate", Some("a \"data \\ か"), None),
            ("input", Some(" isComposing false data "), Some(true)),
            ("input", None, Some(false)),
            ("input", None, None),
            ("compositionend", Some("null"), None),
        ]
    );
    for bad in [
        "event compositionstart 0/1",
        "event compositionend 0/1 data null",
        "event compositionupdate 0/1 data ka",
        "event input 0/1 isComposing yes data null",
        "event input 0/1 isComposing true",
    ] {
        let text = format!("{}\nhtml\n{STEPS}\n- load\n  {bad}\n", fixture_header("1"));
        assert!(shared::Fixture::parse(&text).is_err(), "{bad}");
    }
    for details in [json!({ "data": null }), json!({ "isComposing": true })] {
        let block = json!({ "events": [["compositionend", [0, 1], null, details]] });
        assert!(step_lines(None, &block, &[]).is_err());
    }
}

#[test]
fn motion_events_and_computed_values_after_a_step_read_back_as_the_tests_read_them() {
    let record = json!({
        "events": [
            ["transitionrun", [0, 1], ["opacity", 0, ""]],
            ["animationend", [0, 1, 0], ["fade", 1.25, "::before"]],
            ["click", [0, 1], null],
        ],
        "hover": [], "active": [], "focus": [], "focusVisible": [], "focusWithin": [],
        "activeElement": [0, 1], "offsets": [], "at": null, "points": [],
        "props": [
            [[0, 1], "opacity", "0.25"],
            [[0, 1], "::before color", "rgb(0, 0, 0)"],
            [[0, 1, 0], "opacity", "1"],
            [[0, 1, 0], "::before color", "a: b"],
        ],
    });
    let step = InputStep::parse("wait 250").unwrap();
    let lines = step_lines(Some(&step), &record, &[]).unwrap();
    assert!(
        lines.starts_with(
            "- wait 250\n  event transitionrun 0/1 opacity 0\n  event animationend 0/1/0 fade 1.25 ::before\n  event click 0/1\n"
        ),
        "{lines}"
    );
    assert!(
        lines.ends_with("  | 0/1 opacity: 0.25\n  | 0/1 ::before color: rgb(0, 0, 0)\n  | 0/1/0 opacity: 1\n  | 0/1/0 ::before color: a: b\n"),
        "{lines}"
    );
    let text = format!("{}\nhtml\n{STEPS}\n{lines}", fixture_header("1"));
    let fixture = shared::Fixture::parse(&text).unwrap();
    let [record] = &fixture.steps[..] else {
        panic!("{fixture:?}")
    };
    assert_eq!(record.step, Some(InputStep::Wait(250.0)));
    let motion = |name: &str, elapsed, pseudo: Option<&str>| {
        Some(shared::RecordedMotion {
            name: name.to_owned(),
            elapsed,
            pseudo: pseudo.map(str::to_owned),
        })
    };
    let motions: Vec<_> = record
        .events
        .iter()
        .map(|event| event.motion.clone())
        .collect();
    assert_eq!(
        motions,
        [
            motion("opacity", 0.0, None),
            motion("fade", 1.25, Some("::before")),
            None
        ]
    );
    let prop = |element: &[usize], name: &str, value: &str| shared::StepProp {
        element: element.to_vec(),
        name: name.to_owned(),
        value: value.to_owned(),
    };
    assert_eq!(
        record.props,
        [
            prop(&[0, 1], "opacity", "0.25"),
            prop(&[0, 1], "::before color", "rgb(0, 0, 0)"),
            prop(&[0, 1, 0], "opacity", "1"),
            prop(&[0, 1, 0], "::before color", "a: b"),
        ]
    );
    for bad in [
        "  event transitionend 0/1",
        "  event transitionend 0/1 opacity",
        "  event transitionend 0/1 opacity x",
        "  event transitionend 0/1 opacity 1 before",
        "  event transitionend 0/1 opacity 1 ::before x",
        "  event click 0/1 opacity 1",
        "  | 0/1 opacity 1",
        "  | x opacity: 1",
        "  | 0/1",
    ] {
        let text = format!("{}\nhtml\n{STEPS}\n- load\n{bad}\n", fixture_header("1"));
        assert!(shared::Fixture::parse(&text).is_err(), "{bad}");
    }
    let nameless = json!({ "events": [["animationstart", [0], ["", 0, ""]]] });
    assert!(step_lines(None, &nameless, &[]).is_err());
}

#[test]
fn control_states_and_values_follow_the_other_lines_and_read_back() {
    let states = |open: Value| {
        json!([
            [":checked", [[0, 1, 3]]],
            [":disabled", []],
            [":enabled", [[0, 1, 1], [0, 1, 3]]],
            [":placeholder-shown", [[0, 1, 1]]],
            [":indeterminate", []],
            [":read-write", [[0, 1, 1]]],
            [":open", open],
        ])
    };
    let record = json!({
        "events": [["input", [0, 1, 1]], ["change", [0, 1, 1]]],
        "hover": [], "active": [], "focus": [[0, 1, 1]], "focusVisible": [],
        "focusWithin": [], "activeElement": [0, 1, 1], "offsets": [], "at": null,
        "points": [[[0]]],
        "states": states(json!([])),
        "controls": [
            { "path": [0, 1, 1], "value": "a \"b\"\\\n\u{1}é", "selection": [1, 3, "backward"], "scrollLeft": 2.5 },
            { "path": [0, 1, 3], "value": "on", "checked": true, "indeterminate": false },
            { "path": [0, 1, 5], "value": "", "checked": false },
            { "path": [0, 1, 7], "value": "b", "selectedIndex": -1 },
            { "path": [0, 1, 9], "value": "0.25" },
        ],
    });
    let step = InputStep::parse("type ab").unwrap();
    let lines = step_lines(Some(&step), &record, &[[1.0, 2.0]]).unwrap();
    assert_eq!(
        lines,
        [
            "- type ab",
            "  event input 0/1/1",
            "  event change 0/1/1",
            "  :hover",
            "  :active",
            "  :focus 0/1/1",
            "  :focus-visible",
            "  :focus-within",
            "  activeElement 0/1/1",
            "  point 1 2: 0",
            "  :checked 0/1/3",
            "  :disabled",
            "  :enabled 0/1/1 0/1/3",
            "  :placeholder-shown 0/1/1",
            "  :indeterminate",
            "  :read-write 0/1/1",
            "  :open",
            "  control 0/1/1 selection 1 3 backward scrollLeft 2.5 value \"a \\\"b\\\"\\\\\\n\\u0001é\"",
            "  control 0/1/3 checked true indeterminate false value \"on\"",
            "  control 0/1/5 checked false value \"\"",
            "  control 0/1/7 selectedIndex -1 value \"b\"",
            "  control 0/1/9 value \"0.25\"",
            "",
        ]
        .join("\n")
    );
    let text = format!("{}\nhtml\n{STEPS}\n{lines}", fixture_header("1"));
    let fixture = shared::Fixture::parse(&text).unwrap();
    let read = &fixture.steps[0];
    assert_eq!(read.step, Some(step));
    assert_eq!(read.events.len(), 2);
    assert_eq!(read.checked, [vec![0, 1, 3]]);
    assert_eq!(read.enabled, [vec![0, 1, 1], vec![0, 1, 3]]);
    assert_eq!(read.placeholder_shown, [vec![0, 1, 1]]);
    assert_eq!(read.read_write, [vec![0, 1, 1]]);
    assert!(read.disabled.is_empty() && read.indeterminate.is_empty() && read.open.is_empty());
    let control = |element: &[usize], value: &str| shared::ControlRecord {
        element: element.to_vec(),
        checked: None,
        indeterminate: None,
        selected_index: None,
        selection: None,
        scroll_left: None,
        value: value.to_owned(),
    };
    assert_eq!(
        read.controls,
        [
            shared::ControlRecord {
                selection: Some(shared::TextSelection {
                    start: 1,
                    end: 3,
                    direction: shared::SelectionDirection::Backward,
                }),
                scroll_left: Some(2.5),
                ..control(&[0, 1, 1], "a \"b\"\\\n\u{1}é")
            },
            shared::ControlRecord {
                checked: Some(true),
                indeterminate: Some(false),
                ..control(&[0, 1, 3], "on")
            },
            shared::ControlRecord {
                checked: Some(false),
                ..control(&[0, 1, 5], "")
            },
            shared::ControlRecord {
                selected_index: Some(-1),
                ..control(&[0, 1, 7], "b")
            },
            control(&[0, 1, 9], "0.25"),
        ]
    );

    // A pseudo-class Chromium does not know fails the case.
    let mut unknown = record.clone();
    unknown["states"] = states(Value::Null);
    assert_eq!(
        step_lines(None, &unknown, &[[1.0, 2.0]]).unwrap_err(),
        "Chromium does not know `:open`, so the case cannot be recorded"
    );
    // Without controls in the case, no control lines.
    let mut plain = record.clone();
    plain.as_object_mut().unwrap().remove("states");
    assert!(
        !step_lines(None, &plain, &[[1.0, 2.0]])
            .unwrap()
            .contains(":checked")
    );

    for bad in [
        "  control 0/1 value on",
        "  control 0/1 value \"a",
        "  control 0/1 value \"a\"b\"",
        "  control 0/1 value \"\\q\"",
        "  control 0/1 value \"\\u12\"",
        "  control 0/1",
        "  control x value \"\"",
        "  control 0/1 checked yes value \"\"",
        "  control 0/1 checked true checked true value \"\"",
        "  control 0/1 selection 1 2 sideways value \"\"",
        "  control 0/1 selection 1 value \"\"",
        "  control 0/1 selectedIndex 1.5 value \"\"",
        "  control 0/1 scrollLeft inf value \"\"",
        "  control 0/1 size 3 value \"\"",
        "  :checked 0/x",
    ] {
        let text = format!("{}\nhtml\n{STEPS}\n- load\n{bad}\n", fixture_header("1"));
        assert!(shared::Fixture::parse(&text).is_err(), "{bad}");
    }
}

#[test]
fn the_recorder_only_controls_case_reads_back_with_the_steps_of_its_input() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases/controls/every-control-step.html");
    let steps = input_steps(&sidecar(&case, "input").unwrap()).unwrap();
    let fixture = shared::Fixture::parse(&read(&case.with_extension("expected")).unwrap()).unwrap();
    let recorded: Vec<InputStep> = fixture
        .steps
        .iter()
        .filter_map(|record| record.step.clone())
        .collect();
    assert_eq!(recorded, steps);
    assert!(
        fixture
            .steps
            .iter()
            .all(|record| record.controls.len() == 5)
    );
    let typed = &fixture.steps[2];
    assert_eq!(typed.step, Some(InputStep::Type("ab cd".to_owned())));
    // `maxlength="3"` takes "ab " with one `input` per character.
    assert_eq!(
        typed
            .events
            .iter()
            .filter(|event| event.kind == "input")
            .count(),
        3
    );
    assert_eq!(typed.controls[0].value, "ab ");
}
