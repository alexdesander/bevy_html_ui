//! Tests of the form controls, by topic.

mod look;
mod parsing;
mod random;
mod state;
mod value;

use super::*;
use crate::{Viewport, html::parse};

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

fn body(html: &str) -> Dom {
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>{html}</body></html>");
    parse(&source).unwrap().dom
}

fn id(dom: &Dom, id: &str) -> NodeId {
    dom.element_by_id(id).unwrap()
}

fn error(html: &str) -> String {
    let source = format!("<!DOCTYPE html>\n<html><head></head><body>{html}</body></html>");
    parse(&source).err().unwrap().to_string()
}
