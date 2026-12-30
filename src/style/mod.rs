//! Computed styles: from the stylesheets and `style` attributes to one
//! [`ComputedStyle`] per element.
//!
//! | Module | Topic |
//! | --- | --- |
//! | `index` | the rules of all sheets, filed for a quick lookup |
//! | `styler` | the styling pass: the cascade, computed for one element at a time |
//! | `variables` | custom properties and `var()` |
//! | `computed` | [`ComputedStyle`], and computing the value of a property |
//! | [`animate`] | animations and transitions on top of the cascade |
//! | `invalidate` | which elements a change styles again, and what that changes |
//! | `styles` | where the styles of a document are kept |
//! | `owner` | [`Owner`], an element or a pseudo-element |
//! | `img` | what the attributes of an `<img>` say |

pub mod animate;
mod computed;
mod img;
pub(crate) mod index;
pub(crate) mod invalidate;
mod owner;
mod styler;
mod styles;
mod variables;

pub use computed::{ComputedStyle, Rare, RareStyle};
pub(crate) use img::{SourceLocations, is_img};
pub use owner::Owner;
pub(crate) use owner::OwnerKind;
pub(crate) use styler::{PICKER_ICON_WIDTH, Styler};
pub(crate) use styles::{BarStyles, Styles};
pub use variables::CustomProperties;

use crate::{Diagnostic, Location, NodeId};

/// Where the declaration or the rule is that a [`StyleDiagnostic`] is about.
/// It tells which file the location of the diagnostic is in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StyleOrigin {
    /// The sheet at this index in the entries last given to
    /// [`Document::set_sheets`](super::Document::set_sheets).
    Sheet(usize),
    /// The `style` attribute of this element.
    StyleAttribute(NodeId),
    /// The default stylesheet.
    UserAgent,
    /// The styling pass as a whole, for example when its step budget runs
    /// out. The location is 1:1, because it is in no file.
    Document,
}

/// A problem found while styling a document, and where it is.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct StyleDiagnostic {
    /// What the diagnostic is about.
    pub origin: StyleOrigin,
    /// The problem and its place in the file.
    pub diagnostic: Diagnostic,
}

/// Takes a problem in the sheet or `style` attribute of the origin, at the
/// location in it.
pub(crate) type Report<'a> = dyn FnMut(StyleOrigin, Location, String) + 'a;

/// Who wrote a declaration, which decides its precedence before specificity
/// does.
///
/// Author declarations win over those of the default stylesheet. For
/// `!important` declarations it is the other way around.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Origin {
    /// The default stylesheet, which gives elements their browser look.
    UserAgent,
    /// The stylesheets of the document and the `style` attributes.
    Author,
}
