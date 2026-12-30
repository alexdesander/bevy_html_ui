//! The limits on the input and on the tree.

use super::*;
use crate::limits::{MAX_ATTRIBUTES, MAX_DEPTH, MAX_DIAGNOSTICS, MAX_NODES};

#[test]
fn warnings_past_the_limit_are_left_out_and_the_last_kept_one_says_so() {
    for count in [
        MAX_DIAGNOSTICS - 1,
        MAX_DIAGNOSTICS,
        MAX_DIAGNOSTICS + 1,
        2 * MAX_DIAGNOSTICS,
    ] {
        let source = document(&"<script></script>".repeat(count));
        let warnings = parse(&source).unwrap().warnings;
        let kept = count.min(MAX_DIAGNOSTICS);
        assert_eq!(warnings.len(), kept);
        let (last, before) = warnings.split_last().unwrap();
        assert!(
            before
                .iter()
                .all(|warning| warning.message.contains("`<script>`"))
        );
        // The notice takes the place of the last warning kept.
        let notice = format!("more than {MAX_DIAGNOSTICS} warnings: further ones are left out");
        let message = if count > MAX_DIAGNOSTICS {
            notice.as_str()
        } else {
            "`<script>` is not supported and was skipped"
        };
        assert_eq!(last.message, message, "{count}");
        let column = 17 * (kept as u32 - 1) + 1;
        assert_eq!(last.location, Location { line: 3, column }, "{count}");
    }
}

#[test]
fn the_input_size_limit_is_enforced() {
    let source = document(&"a".repeat(MAX_INPUT_BYTES));
    assert_error(&source, 1, 1, "larger than");
}

#[test]
fn the_depth_limit_is_enforced() {
    // `<body>` is at depth 2.
    let fits = MAX_DEPTH - 2;
    let nested = |count: usize| {
        document(&format!(
            "{}{}",
            "<div>".repeat(count),
            "</div>".repeat(count)
        ))
    };
    assert!(parse(&nested(fits)).is_ok());
    assert_error(
        &nested(fits + 1),
        3,
        5 * fits as u32 + 1,
        "nested deeper than",
    );
    let text_too_deep = document(&format!(
        "{}x{}",
        "<div>".repeat(fits),
        "</div>".repeat(fits)
    ));
    assert_error(&text_too_deep, 3, 5 * fits as u32 + 1, "nested deeper than");
}

#[test]
fn the_node_limit_is_enforced() {
    // The document, `<html>`, `<head>`, `<body>` and the two line breaks
    // around the body's content.
    let fits = MAX_NODES - 6;
    assert!(parse(&document(&"<br>".repeat(fits))).is_ok());
    // One more `<br>` leaves no room for the last line break.
    assert_error(
        &document(&"<br>".repeat(fits + 1)),
        3,
        4 * (fits as u32 + 1) + 1,
        "more than",
    );
}

#[test]
fn the_attribute_limit_is_enforced() {
    let attributes = |count: usize| {
        (0..count)
            .map(|index| format!(" a{index}"))
            .collect::<String>()
    };
    assert!(
        parse(&document(&format!(
            "<div{}></div>",
            attributes(MAX_ATTRIBUTES)
        )))
        .is_ok()
    );
    let source = document(&format!("<div{}></div>", attributes(MAX_ATTRIBUTES + 1)));
    let column = 5 + attributes(MAX_ATTRIBUTES).len() as u32 + 1;
    assert_error(&source, 3, column, "more than");
}

#[test]
fn a_document_of_exactly_the_size_limit_parses() {
    let frame = document("").len();
    let source = document(&"a".repeat(MAX_INPUT_BYTES - frame));
    assert_eq!(source.len(), MAX_INPUT_BYTES);
    assert!(parse(&source).is_ok());
}
