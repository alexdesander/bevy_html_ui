//! The image files that a document uses, and what is known of each.
//!
//! The styles of the elements and the `src` attributes of the `<img>` elements
//! name them. The document neither reads nor decodes files. Its owner asks for
//! the [`images`](crate::Document::images), loads them, and reports the result
//! with [`set_image`](crate::Document::set_image).
//!
//! An image that is still loading paints nothing. But an `<img>` whose `src`
//! changed keeps showing its earlier image until the new one is loaded or has
//! failed.

#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::{
    Dom, Location, NodeId,
    limits::MAX_IMAGES,
    style::{ComputedStyle, Styles},
};

/// What the URL of an image is relative to.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub enum ImageBase {
    /// The document. This is the base for a `<style>` element, an attribute
    /// and a value that Rust set.
    #[default]
    Document,
    /// The stylesheet with this URL, which is the
    /// [`LoadedSheet::url`](crate::css::LoadedSheet::url).
    Sheet(Arc<str>),
}

/// The name of an image file in a document.
///
/// Different names are different sources, even if they lead to the same file:
/// `a.png` and `./a.png`, or `a.png` in two stylesheets.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ImageSource {
    /// The URL as written, with its escapes resolved.
    pub url: Arc<str>,
    /// What the URL is relative to.
    pub base: ImageBase,
}

/// How far the loading of an image is.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum ImageState {
    /// The image is not there yet.
    #[default]
    Loading,
    /// The image could not be loaded.
    Failed,
    /// The image is there.
    Loaded {
        /// The width in pixels.
        width: u32,
        /// The height in pixels.
        height: u32,
    },
}

impl ImageState {
    /// The width and height in pixels, if the image is loaded.
    pub fn size(self) -> Option<(u32, u32)> {
        match self {
            ImageState::Loaded { width, height } => Some((width, height)),
            ImageState::Loading | ImageState::Failed => None,
        }
    }
}

/// Names an image of one document while the document uses it.
///
/// If a source goes out of use and comes back later, it gets another id.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ImageId(u64);

/// An image that a document uses.
#[derive(Clone, PartialEq, Debug)]
pub struct UsedImage {
    /// The id of the image.
    pub id: ImageId,
    /// The file.
    pub source: Arc<ImageSource>,
    /// How far its loading is.
    pub state: ImageState,
    /// Where the file is named, in the document or in the stylesheet that is
    /// the base of the source.
    ///
    /// If several elements use the image, this is the name that the first of
    /// them in tree order has it from. It is as of the last time that the
    /// images were listed.
    pub location: Location,
}

/// All images that a document uses.
#[derive(Default)]
pub(crate) struct Images {
    /// In the order of their ids.
    used: Vec<UsedImage>,
    /// The index in `used` of each source.
    by_source: HashMap<Arc<ImageSource>, usize>,
    /// The earlier image of each `<img>` that still shows it, because the one
    /// that it names is loading.
    held: HashMap<NodeId, Arc<ImageSource>>,
    /// The id of the next new image.
    next: u64,
    /// Changes whenever an image comes into use or goes out of use.
    pub(crate) revision: u64,
}

impl Images {
    /// The images in the order of their ids.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &UsedImage> {
        self.used.iter()
    }

    /// The image `id`, if it is still in use.
    pub(crate) fn of(&self, id: ImageId) -> Option<&UsedImage> {
        self.used.get(self.index_of(id)?)
    }

    /// The image of `source`. `None` if it is not in use, or was left out
    /// because of [`MAX_IMAGES`].
    pub(crate) fn get(&self, source: &ImageSource) -> Option<&UsedImage> {
        self.used.get(*self.by_source.get(source)?)
    }

    /// The image that the `<img>` element `node` with `style` shows. It is the
    /// one that `src` names, or the earlier one while that is loading.
    pub(crate) fn shown(&self, node: NodeId, style: &ComputedStyle) -> Option<&UsedImage> {
        self.get(self.held.get(&node).or(style.source())?)
    }

    /// Sets the state of the image `id`. Returns whether the image looks
    /// different then.
    pub(crate) fn set(&mut self, id: ImageId, state: ImageState) -> bool {
        let Some(index) = self.index_of(id) else {
            return false;
        };
        let old = std::mem::replace(&mut self.used[index].state, state);
        old.size() != state.size()
    }

    fn index_of(&self, id: ImageId) -> Option<usize> {
        self.used.binary_search_by_key(&id, |image| image.id).ok()
    }

    /// Lists the images that `styles` name for the elements in `dom`. Returns
    /// whether some were left out because of [`MAX_IMAGES`].
    ///
    /// `changed` has the `<img>` elements that name another image than before,
    /// each with the earlier one. The element holds on to it while the new one
    /// is loading.
    pub(crate) fn update(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        changed: Vec<(NodeId, Arc<ImageSource>)>,
    ) -> bool {
        for (node, earlier) in changed {
            let is_loaded = self
                .get(&earlier)
                .is_some_and(|image| image.state.size().is_some());
            if is_loaded && !self.held.contains_key(&node) {
                self.held.insert(node, earlier);
            }
        }
        let list = |images: &mut Images| {
            let named = dom
                .descendants(dom.root())
                .flat_map(|node| styles.with_pseudo(node))
                .flat_map(ComputedStyle::image_files);
            images.keep(named)
        };
        let has_left_out = list(self);
        // An image that an `<img>` let go of may be out of use.
        if self.release(styles) {
            return list(self);
        }
        has_left_out
    }

    /// Lets go of the earlier images of the `<img>` elements whose new image is
    /// not loading any more. Returns whether there were some.
    pub(crate) fn release(&mut self, styles: &Styles) -> bool {
        let before = self.held.len();
        let mut held = std::mem::take(&mut self.held);
        held.retain(|&node, _| {
            let source = styles.get(node, None).and_then(ComputedStyle::source);
            source.is_some_and(|source| {
                let image = self.get(source);
                image.is_some_and(|image| image.state == ImageState::Loading)
            })
        });
        self.held = held;
        self.held.len() != before
    }

    /// Makes the sources that `named` gives the ones in use, together with
    /// those that `<img>` elements hold. Returns whether some were left out.
    ///
    /// The first [`MAX_IMAGES`] sources count. Each gets the location at which
    /// it is named first.
    fn keep<'a>(&mut self, named: impl Iterator<Item = (&'a Arc<ImageSource>, Location)>) -> bool {
        let held: HashSet<&Arc<ImageSource>> = self.held.values().collect();
        let mut order = Vec::new();
        let mut seen = HashSet::new();
        let mut has_left_out = false;
        for (source, location) in named {
            if seen.contains(source) {
                continue;
            }
            if order.len() == MAX_IMAGES {
                has_left_out = true;
                break;
            }
            seen.insert(source);
            order.push((source, location));
        }

        let before = self.used.len();
        self.used
            .retain(|image| seen.contains(&image.source) || held.contains(&image.source));
        let mut has_changed = self.used.len() != before;
        if has_changed {
            let sources = self.used.iter().map(|image| image.source.clone());
            self.by_source = sources.zip(0..).collect();
        }
        for (source, location) in order {
            match self.by_source.get(source) {
                Some(&index) => self.used[index].location = location,
                None => {
                    has_changed = true;
                    self.by_source.insert(source.clone(), self.used.len());
                    self.used.push(UsedImage {
                        id: ImageId(self.next),
                        source: source.clone(),
                        state: ImageState::Loading,
                        location,
                    });
                    self.next += 1;
                }
            }
        }
        self.revision += u64::from(has_changed);
        has_left_out
    }
}
