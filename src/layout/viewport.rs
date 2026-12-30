//! The viewport as a scroll container: which element's `overflow` it takes,
//! and how much room its scrollbars leave.

use super::{BoxTree, scrollbar::thickness};
use crate::{Dom, NodeId, css::values::Overflow, style::Styles};

/// The element whose `overflow` applies to the viewport, with its
/// `overflow-x` and `overflow-y`.
///
/// It is `html`, or `body` if the `overflow` of `html` is `visible`. `None` if
/// that of `body` is too.
pub(crate) fn viewport_element(dom: &Dom, styles: &Styles) -> Option<(NodeId, [Overflow; 2])> {
    let overflow = |node: NodeId| {
        let style = styles.get(node, None)?;
        Some([style.overflow_x, style.overflow_y]).filter(|value| *value != [Overflow::Visible; 2])
    };
    let html = dom.document_element()?;
    match overflow(html) {
        Some(value) => Some((html, value)),
        None => {
            let body = dom.body().filter(|&body| dom.parent(body) == Some(html))?;
            Some((body, overflow(body)?))
        }
    }
}

/// [`viewport_element`] if it makes the viewport scroll along an axis, which
/// only `auto` and `scroll` do.
pub(super) fn viewport_overflow(dom: &Dom, styles: &Styles) -> Option<(NodeId, [Overflow; 2])> {
    viewport_element(dom, styles).filter(|(_, value)| {
        value
            .iter()
            .any(|&axis| matches!(axis, Overflow::Auto | Overflow::Scroll))
    })
}

impl BoxTree {
    /// The room that the scrollbars of the viewport take, in CSS px: that of
    /// the horizontal one, then that of the vertical one.
    pub(crate) fn viewport_gutters(&self, dom: &Dom, styles: &Styles) -> [f32; 2] {
        let Some((_, overflow)) = self.viewport else {
            return [0.0; 2];
        };
        let gutters = dom
            .document_element()
            .and_then(|html| Some(thickness(styles, html, styles.get(html, None)?)))
            .unwrap_or_default();
        [0, 1].map(|axis| match overflow[axis] {
            Overflow::Scroll => gutters[axis],
            Overflow::Auto if self.viewport_bars[axis] => gutters[axis],
            _ => 0.0,
        })
    }
}
