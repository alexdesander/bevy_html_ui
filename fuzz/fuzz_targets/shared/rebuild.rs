//! Comparing a document that was changed with one that is built anew.

use bevy_html_ui::{
    Document, ImageId, ImageState, UsedImage,
    css::{PseudoElement, SheetEntry},
};

use super::changes::{Subject, sheet, sheet_sets};

/// Turns transitions off. A change may start one, which a document that is
/// built anew does not have.
const NO_TRANSITIONS: &str = "*, *::before, *::after { transition: none !important }";

/// The sets of [`sheet_sets`], each with a last sheet that turns transitions
/// off. An empty set stays empty.
pub fn sheet_sets_without_transitions(css: &str) -> [Vec<SheetEntry>; 4] {
    sheet_sets(css).map(|mut set| {
        if !set.is_empty() {
            set.push(sheet(NO_TRANSITIONS));
        }
        set
    })
}

/// Lets every image fail that is still loading. While an image is loading, an
/// `<img>` may show an earlier one, which a new document does not have.
pub fn fail_loading_images(document: &mut Document) {
    let loading: Vec<ImageId> = document
        .images()
        .filter(|image| image.state == ImageState::Loading)
        .map(|image| image.id)
        .collect();
    for id in loading {
        document.set_image(id, ImageState::Failed);
    }
}

/// A new document from a clone of the subject's tree, with the same sheets,
/// viewport and states of images. Only its styles are up to date.
pub fn rebuilt(subject: &Subject) -> Document {
    let document = &subject.document;
    let mut fresh = Document::new(document.dom().clone());
    fresh.set_sheets(subject.sheets.clone());
    fresh.set_viewport(document.viewport());
    fresh.update_styles();
    let used: Vec<UsedImage> = fresh.images().cloned().collect();
    for image in used {
        let same = document.images().find(|old| old.source == image.source);
        if let Some(same) = same {
            fresh.set_image(image.id, same.state);
        }
    }
    fresh
}

/// Asserts that both documents have the same computed values, but for those of
/// the pseudo-elements that `skip` names.
///
/// Compares them as values, because their dumps take nearly as long as all the
/// rest.
pub fn assert_same_styles(
    document: &Document,
    fresh: &Document,
    skip: impl Fn(PseudoElement) -> bool,
) {
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        assert_eq!(document.style(node), fresh.style(node), "{node:?}");
        for pseudo in PseudoElement::ALL {
            if skip(pseudo) {
                continue;
            }
            assert_eq!(
                document.pseudo_style(node, pseudo),
                fresh.pseudo_style(node, pseudo),
                "{node:?} {pseudo:?}"
            );
        }
    }
}
