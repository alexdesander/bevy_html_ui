//! The time that a layout of a thousand elements takes.

use std::time::Instant;

use super::*;
use crate::NodeId;

/// The box benchmark, laid out, and its number of elements.
fn thousand_elements() -> (Document, usize) {
    let (css, body) = crate::benchmarks::box_benchmark();
    let mut document = laid_out(&css, &body);
    let dom = document.dom();
    let elements = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .count();
    document.set_viewport(VIEWPORT);
    (document, elements)
}

/// Prints how long boxes and layout take for 1,000 elements; run with
/// `cargo test --release --no-default-features --lib -- --ignored --nocapture layout_time`.
#[test]
#[ignore]
fn layout_time() {
    let (mut document, elements) = thousand_elements();
    let mut times = Vec::new();
    for round in 0..50 {
        document.set_viewport(Viewport {
            width: 801.0 - (round % 2) as f32,
            ..VIEWPORT
        });
        document.update_styles();
        let start = Instant::now();
        document.lay_out();
        times.push(start.elapsed());
    }
    times.sort();
    let work = document.work().laid_out;
    let start = Instant::now();
    document.lay_out();
    let unchanged = start.elapsed();
    assert_eq!(document.work().laid_out, work);
    println!(
        "boxes and layout of {elements} elements: median {:?}, fastest {:?}; an unchanged update: {unchanged:?}",
        times[times.len() / 2],
        times[0]
    );
}

#[test]
fn a_thousand_elements_lay_out() {
    let (document, elements) = thousand_elements();
    assert!(elements >= 1000, "{elements}");
    let dom = document.dom();
    let with_box = dom
        .descendants(dom.root())
        .filter(|&node: &NodeId| document.border_box(node).is_some())
        .count();
    let missing: Vec<String> = dom
        .descendants(dom.root())
        .filter(|&node: &NodeId| dom.tag(node).is_some() && document.border_box(node).is_none())
        .take(5)
        .map(|node| format!("{:?} {:?}", dom.tag(node), dom.classes(node)))
        .collect();
    // All but `head`.
    assert_eq!(with_box, elements - 1, "{missing:?}");
}
