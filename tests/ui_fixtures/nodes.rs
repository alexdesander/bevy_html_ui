//! Finding the nodes of a fixture in a document, and the other way around.

use bevy_html_ui::{Document, Dom, NodeId, css::SelectorList};

use crate::ui_common::{Fixture, FixtureNode, NodePath, fixture_header, path_text};

/// The path of `node`, as fixtures give it.
pub fn node_path(dom: &Dom, mut node: NodeId) -> NodePath {
    let mut path = NodePath::new();
    while let Some(parent) = dom.parent(node) {
        path.push(
            dom.children(parent)
                .position(|child| child == node)
                .unwrap(),
        );
        node = parent;
    }
    path.reverse();
    path
}

/// The paths of the elements at a point of `document`, topmost first.
pub fn paths_at(document: &Document, x: f32, y: f32) -> Vec<NodePath> {
    document
        .elements_at(x, y)
        .into_iter()
        .map(|node| node_path(document.dom(), node))
        .collect()
}

/// `paths` with `separator` between them, or `nothing`.
pub fn paths_text(paths: &[NodePath], separator: &str) -> String {
    if paths.is_empty() {
        return "nothing".to_owned();
    }
    let paths: Vec<String> = paths.iter().map(|path| path_text(path)).collect();
    paths.join(separator)
}

/// The first element that matches `selector`. The error names the case.
pub fn find(case: &str, document: &Document, selector: &str) -> Result<NodeId, String> {
    let dom = document.dom();
    SelectorList::parse(selector)
        .ok()
        .and_then(|list| dom.query_selector(dom.root(), &list))
        .ok_or_else(|| format!("{case}: nothing matches `{selector}`"))
}

/// Reads a dump of this crate as the tree of a fixture, which has the same
/// format.
pub fn read_back(case: &str, dump: &str) -> Result<Fixture, String> {
    Fixture::parse(&format!("{}\n{dump}", fixture_header("1")))
        .map_err(|error| format!("{case}: bevy_html_ui's dump does not read back: {error}"))
}

/// A node that a fixture and a dump of this crate both have.
pub struct SameNode<'a> {
    /// The index in the fixture.
    pub index: usize,
    /// The path, as `0/1/3`.
    pub path: String,
    pub expected: &'a FixtureNode,
    pub actual: &'a FixtureNode,
}

/// The nodes with the same path and the same tree line in both. The tree test
/// reports the others.
pub fn same_nodes<'a>(
    expected: &'a Fixture,
    actual: &'a Fixture,
) -> impl Iterator<Item = SameNode<'a>> {
    let actual_paths = actual.paths();
    expected
        .paths()
        .into_iter()
        .enumerate()
        .filter_map(move |(index, path)| {
            let node = SameNode {
                index,
                path: path_text(&path),
                expected: &expected.nodes[index],
                actual: &actual.nodes[actual_paths.binary_search(&path).ok()?],
            };
            (node.actual.line == node.expected.line).then_some(node)
        })
}
