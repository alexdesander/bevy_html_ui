//! What goes into which type, and how failures are reported.

use super::*;

#[test]
fn values_that_do_not_convert_are_reported_once_per_binding_and_kind_and_not_written() {
    let mut data = Data::new();
    let (mut document, _) = page(
        "<input id=l type=range min=0 max=1000 data-value=\"settings.level\">\n\
         <input id=c type=range min=0 max=1 step=any data-value=\"settings.count\">\n\
         <input id=x type=radio value=Insane data-checked=\"settings.difficulty\">\n\
         <input id=t data-value=\"settings.channels\">\n\
         <input id=k type=checkbox data-checked=\"settings.keys['jump']\">",
        &data,
    );
    // Overflowing an integer, then the same failure again: one report.
    data.change(|settings| settings.level = 255);
    frame(&mut document, &mut data);
    step(&mut document, &data, "l", Nav::Right);
    let (results, diagnostics) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [Some(WriteErrorKind::Range)]);
    assert_eq!(
        messages(&diagnostics),
        [(
            3,
            51,
            "the two-way binding cannot write `settings.level`: 256 does not fit in u8"
        )]
    );
    step(&mut document, &data, "l", Nav::Right);
    let (results, diagnostics) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [Some(WriteErrorKind::Range)]);
    assert!(diagnostics.is_empty());
    assert_eq!(data.settings.level, 255);
    // After a write that works, the failure is reported again.
    step(&mut document, &data, "l", Nav::Left);
    step(&mut document, &data, "l", Nav::Left);
    step(&mut document, &data, "l", Nav::Left);
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [None]);
    assert_eq!(data.settings.level, 254);
    data.change(|settings| settings.level = 255);
    frame(&mut document, &mut data);
    step(&mut document, &data, "l", Nav::Right);
    let (_, diagnostics) = frame(&mut document, &mut data);
    assert_eq!(diagnostics.len(), 1);
    // A fraction into an integer.
    step(&mut document, &data, "c", Nav::Right);
    let (results, diagnostics) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [Some(WriteErrorKind::Range)]);
    assert_eq!(
        messages(&diagnostics),
        [(
            4,
            57,
            "the two-way binding cannot write `settings.count`: 0.01 is not an integer"
        )]
    );
    assert_eq!(data.settings.count, -2);
    // An unknown variant.
    activate(&mut document, &data, "x");
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [Some(WriteErrorKind::Variant)]);
    assert_eq!(data.settings.difficulty, Difficulty::Normal);
    // Text into a list, a boolean into a number: the wrong type.
    type_into(&mut document, &data, "t", "a");
    activate(&mut document, &data, "k");
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(
        kinds(&results),
        [Some(WriteErrorKind::Type), Some(WriteErrorKind::Type)]
    );
    assert_eq!(data.settings.keys["jump"], 32);
}

#[test]
fn failures_of_removed_controls_are_dropped_as_they_pile_up() {
    let data = Data::new();
    let (mut document, _) = page("<input id=t>", &data);
    let location = Location::START;
    let fail = |document: &mut Document, node: NodeId| {
        let write = Write::new(
            "settings",
            Vec::new(),
            WriteValue::Bool(true),
            location,
            node,
        );
        let error = WriteError {
            kind: WriteErrorKind::Type,
            message: "no".into(),
        };
        document.report_write(&write, Err(error));
    };
    // As loop copies made, failing and freed again and again.
    for _ in 0..1000 {
        let node = document.dom_mut().create_element("input").unwrap();
        fail(&mut document, node);
        document.dom_mut().remove(node);
    }
    let live = id(&document, "t");
    fail(&mut document, live);
    let failing = &document.bindings().writes.failing;
    assert!(failing.len() <= 128, "{}", failing.len());
    assert!(failing.contains_key(&(location, live)));
}

#[test]
fn writes_convert_as_their_fields_want_and_leave_failing_data_alone() {
    use crate::bind::write::{Key, Step};

    let write = |path: &[&str], value: WriteValue| {
        let path = path
            .iter()
            .map(|step| {
                if let Some(key) = step.strip_prefix('#') {
                    Step::Index(Key::Text(key.into()))
                } else if let Some(index) = step.strip_prefix('[') {
                    Step::Index(Key::Integer(index.parse().unwrap()))
                } else {
                    Step::Field((*step).into())
                }
            })
            .collect();
        let location = Location::START;
        Write::new("settings", path, value, location, crate::Dom::new().root())
    };
    let mut root = settings();
    let ok = |result: Result<(), WriteError>| assert_eq!(result, Ok(()));
    let kind = |result: Result<(), WriteError>| result.unwrap_err().kind;
    ok(write(&["keys", "#jump"], WriteValue::Number(1e9)).apply(&mut root));
    assert_eq!(root.keys["jump"], 1_000_000_000);
    ok(write(
        &["channels", "[1", "volume"],
        WriteValue::Typed("0.5".into()),
    )
    .apply(&mut root));
    assert_eq!(root.channels[1].volume, 0.5);
    ok(write(&["pair", "0"], WriteValue::Text("12".into())).apply(&mut root));
    assert_eq!(root.pair.0, 12);
    ok(write(&["gamma"], WriteValue::Number(0.5)).apply(&mut root));
    assert_eq!(root.gamma, Some(0.5));
    ok(write(&["music"], WriteValue::Text("false".into())).apply(&mut root));
    assert!(!root.music);
    let before = root.clone();
    assert_eq!(
        kind(write(&["keys", "#run"], WriteValue::Number(1.0)).apply(&mut root)),
        WriteErrorKind::Path
    );
    assert_eq!(
        kind(write(&["channels", "[2", "volume"], WriteValue::Number(1.0)).apply(&mut root)),
        WriteErrorKind::Path
    );
    assert_eq!(
        kind(write(&["nope"], WriteValue::Number(1.0)).apply(&mut root)),
        WriteErrorKind::Path
    );
    assert_eq!(
        kind(write(&["volume"], WriteValue::Number(1e300)).apply(&mut root)),
        WriteErrorKind::Range
    );
    assert_eq!(
        kind(write(&["count"], WriteValue::Number(-3e9)).apply(&mut root)),
        WriteErrorKind::Range
    );
    assert_eq!(
        kind(write(&["level"], WriteValue::Number(-1.0)).apply(&mut root)),
        WriteErrorKind::Range
    );
    assert_eq!(
        kind(write(&["name"], WriteValue::Number(1.0)).apply(&mut root)),
        WriteErrorKind::Type
    );
    assert_eq!(
        kind(write(&["difficulty"], WriteValue::Text("Custom".into())).apply(&mut root)),
        WriteErrorKind::Type
    );
    assert_eq!(
        kind(write(&["level"], WriteValue::Typed("1.".into())).apply(&mut root)),
        WriteErrorKind::Unfinished
    );
    assert_eq!(root, before);
    // `check` says what `apply` would do, without doing it.
    assert_eq!(
        write(&["level"], WriteValue::Number(3.0)).check(&root),
        Ok(false)
    );
    assert_eq!(
        write(&["level"], WriteValue::Number(4.0)).check(&root),
        Ok(true)
    );
    assert_eq!(root, before);
}

#[test]
fn two_way_bindings_that_are_not_writable_paths_or_on_other_elements_are_load_errors() {
    let data = Data::new();
    let (_, diagnostics) = page(
        "<input data-value=\"settings.level + 1\">\n\
         <div data-value=\"settings.name\"></div>\n\
         <input type=range data-checked=\"settings.music\">\n\
         <input data-value=\"settings.channels[0\">\n\
         <ul><li data-for=\"c, i : settings.channels\"><input data-value=\"i\"></li></ul>\n\
         <ul><li data-for=\"c : settings.music ? settings.channels : null\"><input data-value=\"c.name\"></li></ul>",
        &data,
    );
    assert_eq!(
        messages(&diagnostics),
        [
            (
                3,
                20,
                "`data-value` is a path that can be written to: a source, its fields, `.0` and `[index]` steps, or a loop's entry of such a list"
            ),
            (
                4,
                18,
                "`data-value` applies to text and password fields, textareas, range sliders and selects"
            ),
            (
                5,
                33,
                "`data-checked` applies to checkboxes and radio buttons"
            ),
            (
                6,
                39,
                "the binding does not parse: expected `]`, found the end"
            ),
            (
                7,
                64,
                "`data-value` is a path that can be written to: a source, its fields, `.0` and `[index]` steps, or a loop's entry of such a list"
            ),
            (
                8,
                85,
                "`data-value` is a path that can be written to: a source, its fields, `.0` and `[index]` steps, or a loop's entry of such a list"
            ),
        ]
    );
}
