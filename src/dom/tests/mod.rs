//! Tests of the document tree, by topic.

mod attributes;
mod changes;
mod ids;
mod inline_style;
mod limits;
mod text;
mod tree;

use super::*;

fn element(dom: &mut Dom, parent: NodeId, tag: &str) -> NodeId {
    let node = dom.create_element(tag).unwrap();
    dom.append_child(parent, node).unwrap();
    node
}

fn tags(dom: &Dom, nodes: impl Iterator<Item = NodeId>) -> Vec<String> {
    nodes
        .map(|node| match dom.kind(node).unwrap() {
            NodeKind::Element { tag } => tag.to_owned(),
            NodeKind::Text(text) => format!("'{text}'"),
            NodeKind::Document => "#document".to_owned(),
        })
        .collect()
}
