//! Nodes named by their place in the tree.

/// The child indices from the document to a node: `[0]` is `html`, and
/// `[0, 2]` its third child. Text nodes count.
pub type NodePath = Vec<usize>;

/// Reads a path such as `0/1/3`.
pub(super) fn read_path(text: &str) -> Option<NodePath> {
    text.split('/').map(|index| index.parse().ok()).collect()
}

/// Reads paths that are separated by white space.
pub(super) fn read_paths(text: &str) -> Option<Vec<NodePath>> {
    text.split_whitespace().map(read_path).collect()
}

/// Writes a path as `0/1/3`.
pub fn path_text(path: &[usize]) -> String {
    let indices: Vec<String> = path.iter().map(usize::to_string).collect();
    indices.join("/")
}

/// The paths of nodes that are listed in tree order by their depths.
///
/// The result is sorted, so `binary_search` finds a path in it.
pub fn tree_paths(depths: &[usize]) -> Vec<NodePath> {
    let mut path = NodePath::new();
    depths
        .iter()
        .map(|&depth| {
            path.truncate(depth + 1);
            match path.get_mut(depth) {
                Some(last) => *last += 1,
                None => path.push(0),
            }
            path.clone()
        })
        .collect()
}
