//! The parsed tree of every case.

use std::path::Path;

use bevy_html_ui::dump;

use crate::{
    report::Report,
    ui_common::{
        Difference, Fixture, Kind, NodePath, TREE_ONLY, case_name, cases, groups, parsed,
        path_text, tree_paths,
    },
};

#[test]
fn every_case_parses_to_the_tree_chromium_built() {
    let groups = groups();
    assert!(groups.iter().any(|group| group == "html"));
    let mut report = Report::new(Kind::Tree);
    for group in &groups {
        let cases = cases(group);
        assert!(!cases.is_empty(), "group {group} has no cases");
        for case in &cases {
            report.add(check_tree(case));
        }
    }
    report.finish();
}

/// Compares the tree of a case with its fixture. The error says why they
/// cannot be compared.
fn check_tree(case: &Path) -> Result<Vec<Difference>, String> {
    let name = case_name(case);
    let dom = parsed(case)?.dom;
    let fixture = Fixture::of(case)?;
    let has_boxes = fixture
        .nodes
        .iter()
        .any(|node| node.rect.is_some() || !node.fragments.is_empty());
    if has_boxes && case.with_file_name(TREE_ONLY).exists() {
        return Err(format!(
            "{name}: the fixture has boxes but the group is tree-only; record it"
        ));
    }
    Ok(compare_tree(&name, &fixture, &dump::tree(&dom)))
}

/// Compares `dump`, a tree of this crate, with the fixture's, node by node.
///
/// Nodes with the same path belong together. A node that only one side has is
/// reported, but not its descendants.
pub fn compare_tree(name: &str, fixture: &Fixture, dump: &str) -> Vec<Difference> {
    let expected_lines: Vec<String> = fixture
        .nodes
        .iter()
        .map(|node| format!("{}{}", "  ".repeat(node.depth), node.line))
        .collect();
    let expected_paths = fixture.paths();
    let actual_lines: Vec<&str> = dump.lines().collect();
    let depths: Vec<usize> = actual_lines.iter().map(|line| depth(line)).collect();
    let actual_paths = tree_paths(&depths);
    let difference = |line: usize, path: &[usize], expected: &str, actual: &str| Difference {
        case: name.to_owned(),
        path: path_text(path),
        message: format!(
            "{name}: line {line} of the fixture (node {}) differs:\n  chromium: {expected}\n  ours:     {actual}",
            path_text(path),
        ),
    };

    let mut differences = Vec::new();
    for (index, path) in expected_paths.iter().enumerate() {
        let actual = actual_paths
            .binary_search(path)
            .ok()
            .map(|found| actual_lines[found]);
        if actual.is_none() && !has_parent(&actual_paths, path) {
            continue;
        }
        if actual != Some(expected_lines[index].as_str()) {
            differences.push(difference(
                fixture.line_number(index),
                path,
                &expected_lines[index],
                actual.unwrap_or("(no node)"),
            ));
        }
    }
    for (index, path) in actual_paths.iter().enumerate() {
        if expected_paths.binary_search(path).is_err() && has_parent(&expected_paths, path) {
            // The line where the fixture would have the node.
            let line = fixture.line_number(expected_paths.partition_point(|other| other < path));
            differences.push(difference(line, path, "(no node)", actual_lines[index]));
        }
    }
    differences
}

/// How deep the node of an indented line is.
fn depth(line: &str) -> usize {
    (line.len() - line.trim_start_matches(' ').len()) / 2
}

/// Whether `path` is the root, or its parent is in the sorted `paths`.
fn has_parent(paths: &[NodePath], path: &[usize]) -> bool {
    path.len() == 1
        || paths
            .binary_search(&path[..path.len() - 1].to_vec())
            .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture_format::FIXTURE;

    /// The messages of the differences `compare_tree` finds.
    fn messages(fixture: &Fixture, dump: &str) -> Vec<String> {
        compare_tree("html/case.html", fixture, dump)
            .into_iter()
            .map(|difference| difference.message)
            .collect()
    }

    #[test]
    fn a_mismatch_names_the_case_the_fixture_line_and_both_lines() {
        let fixture = Fixture::parse(FIXTURE).unwrap();
        let dump = "html\n  head\n    \"a @ b\"\n  body.x\\ @\\ y [title=\"1 @ 2\"]\n    \"two lines\"\n    div\n";
        assert_eq!(
            messages(&fixture, dump),
            [
                "html/case.html: line 8 of the fixture (node 0/1/1) differs:\n  chromium:     p\n  ours:         div"
            ]
        );

        let short = "html\n  head\n    \"a @ b\"\n";
        let errors = messages(&fixture, short);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("html/case.html: line 6 of the fixture (node 0/1) differs:"));
        assert!(errors[0].ends_with("ours:     (no node)"));
    }

    #[test]
    fn a_node_chromium_did_not_build_is_reported_at_the_line_after_the_tree() {
        let fixture =
            Fixture::parse("# chromium 1 viewport 800x600\nhtml\n  | color: red\n").unwrap();
        assert_eq!(
            messages(&fixture, "html\n  head\n"),
            [
                "html/case.html: line 4 of the fixture (node 0/0) differs:\n  chromium: (no node)\n  ours:       head"
            ]
        );
        let empty = Fixture::parse("# chromium 1 viewport 800x600\n").unwrap();
        let errors = messages(&empty, "html\n");
        assert!(errors[0].starts_with("html/case.html: line 2 of the fixture (node 0) differs:"));
    }

    #[test]
    fn a_node_only_one_side_has_is_reported_without_its_descendants() {
        let fixture = Fixture::parse(
            "# chromium 1 viewport 800x600\nhtml\n  head\n  body\n    p\n    a\n    b\n",
        )
        .unwrap();
        let paths: Vec<String> = compare_tree(
            "html/case.html",
            &fixture,
            "html\n  body\n    div\n    a\n    i\n",
        )
        .into_iter()
        .map(|difference| difference.path)
        .collect();
        // `head` is missing, so the `body` of this crate is at 0/0 and the fixture's at
        // 0/1 has no counterpart: its children are not reported one by one.
        assert_eq!(paths, ["0/0", "0/1", "0/0/0", "0/0/1", "0/0/2"]);
    }
}
