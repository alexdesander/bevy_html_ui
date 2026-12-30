//! Stable text dumps of a document, for tests and bug reports.
//!
//! | File | What it dumps |
//! | --- | --- |
//! | `nodes` | the tree, alone or with the state of controls or with boxes |
//! | `style` | computed styles and the rules that match an element |
//! | `items` | the display list |
//! | `format` | names, strings and numbers, as all dumps write them |

mod format;
mod items;
mod nodes;
mod style;
#[cfg(test)]
mod tests;

#[cfg(feature = "plugin")]
pub(crate) use format::element_with_classes;
pub use format::{escape_name, quote};
pub use items::display_list;
pub use nodes::{boxes, controls, tree};
#[cfg(feature = "plugin")]
pub(crate) use style::format_rules;
pub use style::{element_styles, matched_rules, styles};
