//! What a control shows, as the style, layout and paint stages need it.

use std::sync::Arc;

use super::{
    ControlKind,
    number::parse_non_negative,
    range::{Progress, progress},
    text_field::{normalize_lines, sanitize_text},
};
use crate::{Dom, ElementState, NodeId};

/// The largest `size` of a text field, as Chromium bounds it.
const MAX_SIZE: u32 = 0x7FFF_FFFF;

/// The columns of a text field without a `size` or `cols` of its own.
const DEFAULT_COLUMNS: u32 = 20;

/// The rows of a textarea without a `rows` of its own.
const DEFAULT_ROWS: u32 = 2;

/// What a control shows.
///
/// The style of its element carries it. So a change of it styles the element
/// again, and [`lays_out_differently`](Self::lays_out_differently) tells
/// whether it also has to be laid out again.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ControlLook {
    pub(crate) kind: ControlKind,
    pub(crate) checked: bool,
    pub(crate) indeterminate: bool,
    pub(crate) disabled: bool,
    /// How far a range or progress is filled, from 0 to 1. `None` for an
    /// indeterminate progress and for other controls.
    pub(crate) position: Option<f32>,
    /// The text that a text field or select shows. For a text field, this is
    /// its value, in bullets for a password, or its placeholder. For a
    /// select, it is the label of the selected option.
    pub(crate) text: Arc<str>,
    /// How many characters wide a text field is.
    pub(crate) size: u32,
    /// How many lines high a textarea is.
    pub(crate) rows: u32,
    /// The labels of a select's options. The widest one sets its width.
    pub(crate) labels: Arc<[Arc<str>]>,
    /// Whether the control paints the default look of this UI. It does with
    /// `appearance: auto`, except that a background or border of the author
    /// turns it off for a button, text field or select.
    pub(crate) default_look: bool,
    /// Whether the pointer is over the control. The default look shows this
    /// and the next two.
    pub(crate) hover: bool,
    /// Whether the control is pressed.
    pub(crate) active: bool,
    pub(crate) focus_visible: bool,
}

impl ControlLook {
    /// Whether the control has to be laid out again when its look changes to
    /// `other`.
    pub(crate) fn lays_out_differently(&self, other: &ControlLook) -> bool {
        self.kind != other.kind
            || self.default_look != other.default_look
            || self.text != other.text
            || self.size != other.size
            || self.rows != other.rows
            || self.labels != other.labels
    }
}

impl Dom {
    /// What the control `node` shows, if it is one. The style decides later
    /// whether it has the default look.
    pub(crate) fn control_look(&self, node: NodeId) -> Option<ControlLook> {
        let kind = self.control_kind(node)?;
        let state = self.state(node);
        let mut look = ControlLook {
            kind,
            checked: state.contains(ElementState::CHECKED),
            indeterminate: state.contains(ElementState::INDETERMINATE),
            disabled: state.contains(ElementState::DISABLED),
            position: None,
            text: Arc::from(""),
            size: 0,
            rows: 1,
            labels: Arc::new([]),
            default_look: false,
            hover: state.contains(ElementState::HOVER),
            active: state.contains(ElementState::ACTIVE),
            focus_visible: state.contains(ElementState::FOCUS_VISIBLE),
        };
        match kind {
            ControlKind::Range => look.position = self.range_position(node),
            ControlKind::Progress => {
                let Progress { value, max } = progress(self, node);
                look.position = (!look.indeterminate).then_some((value / max) as f32);
            }
            ControlKind::Textarea => {
                look.size = self.dimension(node, "cols", DEFAULT_COLUMNS);
                look.rows = self.dimension(node, "rows", DEFAULT_ROWS);
                look.text = self.shown_text(node, kind);
            }
            ControlKind::Text | ControlKind::Password => {
                look.size = self.dimension(node, "size", DEFAULT_COLUMNS);
                look.text = self.shown_text(node, kind);
            }
            ControlKind::Select => {
                look.text = self
                    .selected_option(node)
                    .map(|option| self.option_label(option))
                    .unwrap_or_default()
                    .into();
                look.labels = self
                    .options(node)
                    .map(|option| Arc::from(self.option_label(option)))
                    .collect();
            }
            _ => {}
        }
        Some(look)
    }

    /// The text that the text field `field` shows.
    fn shown_text(&self, field: NodeId, kind: ControlKind) -> Arc<str> {
        let value = self.value(field).unwrap_or_default();
        if !value.is_empty() {
            return if kind == ControlKind::Password {
                "\u{2022}".repeat(value.chars().count()).into()
            } else {
                value.into()
            };
        }
        let placeholder = self.attribute(field, "placeholder").unwrap_or_default();
        if kind == ControlKind::Textarea {
            normalize_lines(placeholder).into()
        } else {
            sanitize_text(placeholder).into()
        }
    }

    /// A size of a text field from the attribute `name`, or `default` where
    /// that is not a number above 0.
    fn dimension(&self, field: NodeId, name: &str, default: u32) -> u32 {
        self.attribute(field, name)
            .and_then(parse_non_negative)
            .filter(|&size| size > 0)
            .map_or(default, |size| size.min(u64::from(MAX_SIZE)) as u32)
    }
}
