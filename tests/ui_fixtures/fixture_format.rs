//! How `ui_common` reads fixtures.

use crate::ui_common::{Fixture, path_text};

/// A fixture with every kind of line but the steps.
pub const FIXTURE: &str = "# chromium 1.2.3 viewport 800x600
html @ 0 0 800 600
  | color: rgb(0, 0, 0)
  head
    \"a @ b\"
  body.x\\ @\\ y [title=\"1 @ 2\"] @ 8 8 784 18.5
    \"two lines\" @ 8 8 24 10; 8 18 30.25 10
    p
? p
0/1/1
? [x
! invalid
at 10 20.5: 0/1/1 0/1 0
at 0 0: 0
";

#[test]
fn a_fixture_reads_boxes_fragments_properties_and_selectors() {
    let fixture = Fixture::parse(FIXTURE).unwrap();
    assert_eq!(fixture.version, "1.2.3");
    let lines: Vec<_> = fixture
        .nodes
        .iter()
        .map(|node| (node.depth, node.line.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (0, "html"),
            (1, "head"),
            (2, "\"a @ b\""),
            (1, "body.x\\ @\\ y [title=\"1 @ 2\"]"),
            (2, "\"two lines\""),
            (2, "p"),
        ]
    );
    assert_eq!(fixture.nodes[0].rect, Some([0.0, 0.0, 800.0, 600.0]));
    assert_eq!(
        fixture.nodes[0].props,
        [("color".to_owned(), "rgb(0, 0, 0)".to_owned())]
    );
    assert_eq!(fixture.nodes[1].rect, None);
    assert_eq!(fixture.nodes[3].rect, Some([8.0, 8.0, 784.0, 18.5]));
    assert_eq!(
        fixture.nodes[4].fragments,
        [[8.0, 8.0, 24.0, 10.0], [8.0, 18.0, 30.25, 10.0]]
    );
    assert_eq!(fixture.selectors[0].matches, Some(vec![vec![0, 1, 1]]));
    assert_eq!(fixture.selectors[1].selector, "[x");
    assert_eq!(fixture.selectors[1].matches, None);
    assert_eq!(fixture.points.len(), 2);
    assert_eq!((fixture.points[0].x, fixture.points[0].y), (10.0, 20.5));
    assert_eq!(
        fixture.points[0].elements,
        [vec![0, 1, 1], vec![0, 1], vec![0]]
    );
}

#[test]
fn a_quote_or_backslash_escaped_in_a_text_does_not_hide_its_boxes() {
    let fixture = Fixture::parse(
        "# chromium 1 viewport 800x600\nhtml\n  \"say \\\"a @ b\\\"\" @ 1 2 3 4\n  \"ends in \\\\\" @ -1.5 0 2e-7 1\n",
    )
    .unwrap();
    assert_eq!(fixture.nodes[1].line, "\"say \\\"a @ b\\\"\"");
    assert_eq!(fixture.nodes[1].fragments, [[1.0, 2.0, 3.0, 4.0]]);
    assert_eq!(fixture.nodes[2].line, "\"ends in \\\\\"");
    assert_eq!(fixture.nodes[2].fragments, [[-1.5, 0.0, 2e-7, 1.0]]);
}

#[test]
fn a_fixture_that_cannot_be_read_names_the_line() {
    let header = "# chromium 1 viewport 800x600\n";
    for (body, line) in [
        ("html\n   head\n", 3),
        ("html\n\n", 3),
        ("  | color: red\n", 2),
        ("html\n  | color red\n", 3),
        ("html @ 0 0 1 1; 0 0 1 1\n", 2),
        ("html @ 0 0 1\n", 2),
        ("html @ 0 0 1 x\n", 2),
        ("html\n  \"a\" @ 0 0 1 1; 0 0 1\n", 3),
        ("html\n? p\n0/x\n", 4),
        ("html\n? p\n! invalid\n0\n", 5),
        ("html\n? p\n0\n! invalid\n", 5),
        ("html\nat 1 2: 0\n? p\n", 4),
        ("html\nat 1: 0\n", 3),
        ("html\nat 1 2: 0/x\n", 3),
    ] {
        let error = Fixture::parse(&format!("{header}{body}")).unwrap_err();
        assert!(
            error.starts_with(&format!("line {line}: ")),
            "{body:?}: {error}"
        );
    }
    for header in [
        "",
        "html\n",
        "# chromium 1 viewport 800x513\n",
        "# firefox 1 viewport 800x600\n",
    ] {
        let error = Fixture::parse(header).unwrap_err();
        assert!(
            error.starts_with("line 1: bad header"),
            "{header:?}: {error}"
        );
    }
}

#[test]
fn a_node_path_and_line_number_count_text_nodes_and_properties() {
    let fixture = Fixture::parse(FIXTURE).unwrap();
    let paths: Vec<String> = fixture.paths().iter().map(|path| path_text(path)).collect();
    assert_eq!(paths, ["0", "0/0", "0/0/0", "0/1", "0/1/0", "0/1/1"]);
    let lines: Vec<usize> = (0..=fixture.nodes.len())
        .map(|index| fixture.line_number(index))
        .collect();
    assert_eq!(lines, [2, 4, 5, 6, 7, 8, 9]);
}
