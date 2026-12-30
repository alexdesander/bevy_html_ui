//! Tests of the parser, by topic.

mod errors;
mod limits;
mod sources;
mod text;
mod tree;

use super::*;
use crate::dump;

/// A document whose body holds `body`, which starts at line 3, column 1.
fn document(body: &str) -> String {
    format!("<!DOCTYPE html>\n<html><head></head><body>\n{body}\n</body></html>")
}

fn tree(source: &str) -> String {
    dump::tree(&parse(source).unwrap().dom)
}

/// The tree below `<body>`, its own lines unindented.
fn body_tree(body: &str) -> String {
    let tree = tree(&document(body));
    let lines: Vec<&str> = tree
        .lines()
        .skip_while(|line| *line != "  body")
        .skip(1)
        .map(|line| &line[4..])
        .collect();
    lines.join("\n")
}

#[track_caller]
fn assert_error(source: &str, line: u32, column: u32, message: &str) {
    let error = parse(source).err().expect("the document should be refused");
    assert_eq!(
        (error.location.line, error.location.column),
        (line, column),
        "{error}"
    );
    assert!(error.message.contains(message), "{error}");
}
