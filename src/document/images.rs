//! The images that a document uses, for whoever loads them.

use super::Document;
use crate::image::{ImageId, ImageState, UsedImage};

impl Document {
    /// The image files that the document uses: those that the styles of its
    /// elements and the `src` of its `<img>`s name, as of the last
    /// [`update_styles`](Self::update_styles).
    ///
    /// They come in the order in which they came into use. Elements without a
    /// box count too. An image goes once nothing names it any more, with one
    /// exception: an `<img>` whose `src` changed keeps the image it shows
    /// until the new one is there or has failed.
    pub fn images(&self) -> impl Iterator<Item = &UsedImage> {
        self.images.iter()
    }

    /// The image `id`, while the document uses it.
    pub(crate) fn image(&self, id: ImageId) -> Option<&UsedImage> {
        self.images.of(id)
    }

    /// Says what became of the image `id`. Does nothing if the document does
    /// not use it any more.
    ///
    /// A loaded image, or one of another size, shows at the next
    /// [`update`](Self::update). That update paints again, and lays out the
    /// `<img>`s whose size may depend on the image.
    pub fn set_image(&mut self, id: ImageId, state: ImageState) {
        let looks_different = self.images.set(id, state);
        // The image that an `<img>` showed until now may go out of use.
        let has_released = state != ImageState::Loading && self.images.release(&self.styles);
        self.styles.other_files |= has_released;
        if looks_different || has_released {
            self.image_sizes_changed = true;
            self.discard_painting();
        }
    }

    /// Changes whenever an image came into use or went out of it.
    #[cfg(any(test, feature = "plugin"))]
    pub(crate) fn images_revision(&self) -> u64 {
        self.images.revision
    }
}
