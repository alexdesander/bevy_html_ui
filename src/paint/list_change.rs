//! What changed in a display list since an earlier revision, so that the
//! renderer can update its data instead of building it anew.

use std::ops::Range;

use super::InlineKey;

/// How a display list differs from the one of the revision `from`.
///
/// The clips, transforms, opacities and the size are the same in both lists,
/// except where a field says otherwise.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ListChange {
    pub from: u64,
    /// The items that were replaced, in order and without overlap.
    pub splices: Vec<Splice>,
    /// The inline roots whose glyph runs changed, while their
    /// [`Item::Text`](super::Item::Text) stayed the same.
    pub texts: Vec<InlineKey>,
    /// Whether transforms may differ, because content scrolled or a transform
    /// changed. The clips in their spaces move along, and all splices keep the
    /// number of items.
    pub transforms: bool,
    /// Whether opacities may differ.
    pub opacities: bool,
    /// Where the new clips and the new transforms start, if the top layer was
    /// built anew. It has the last ones of both lists.
    pub appended: Option<(usize, usize)>,
}

impl ListChange {
    /// A change from the revision `from` that says that nothing differs yet.
    pub(super) fn since(from: u64) -> ListChange {
        ListChange {
            from,
            splices: Vec::new(),
            texts: Vec::new(),
            transforms: false,
            opacities: false,
            appended: None,
        }
    }
}

/// Items of a display list that were painted again.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Splice {
    /// Where the replaced items were in the previous list.
    pub old: Range<usize>,
    /// Where the items in their place are in the new list.
    pub new: Range<usize>,
}
