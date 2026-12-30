//! Brings text up to date before layout: shapes the inline roots whose
//! content changed, and measures the controls whose size follows from their
//! font.

use std::{cmp::Reverse, collections::HashMap, sync::Mutex};

use super::{
    BoxId, BoxKind, BoxTree, InlineLayout, Refresh, Shapers,
    inline::{ContentSource, KnownKey, SingleLine},
    style::style_of,
    text::{ShapeKey, control_size, loaded_families},
};
use crate::{Dom, FontEnv, Viewport, style::Styles};

/// Parallel shaping starts at this many inline roots and bytes of text. Less
/// work does not repay waking the workers and preparing their fonts.
const MIN_PARALLEL_ROOTS: usize = 32;
const MIN_PARALLEL_BYTES: usize = 512;

/// The shaped inline layouts of boxes that are gone, by what they were shaped
/// from. New inline roots take them instead of shaping again.
#[derive(Default)]
pub(crate) struct Shaped(HashMap<ShapeKey, Vec<InlineLayout>>);

impl Shaped {
    /// Adds `inline`, if it was shaped.
    pub(super) fn add(&mut self, inline: InlineLayout) {
        if let Some(key) = inline.shape_key().cloned() {
            self.0.entry(key).or_default().push(inline);
        }
    }

    /// Moves all of `other` into this one.
    pub(super) fn append(&mut self, other: Shaped) {
        for (key, layouts) in other.0 {
            self.0.entry(key).or_default().extend(layouts);
        }
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Takes out a layout that was shaped from `key`.
    fn take(&mut self, key: &ShapeKey) -> Option<InlineLayout> {
        self.0.get_mut(key)?.pop()
    }
}

/// An inline root of which only the text changed.
pub(super) struct Reshaped {
    pub(super) id: BoxId,
    /// What layout read of its old text, if layout around it may stay when
    /// the new text measures the same.
    pub(super) previous: Option<SingleLine>,
}

/// One pass over the inline roots that need work.
struct ShapePass<'a, 'f> {
    dom: &'a Dom,
    styles: &'a Styles,
    fonts: &'a mut FontEnv<'f>,
    /// The names of the font families, once a root needed them.
    loaded: Option<Vec<String>>,
    /// Shaped layouts for roots with the same content to take.
    shaped: Shaped,
    /// Whether to collect the roots to shape in `jobs` instead of shaping
    /// them at once.
    collect: bool,
    jobs: Vec<ShapeJob>,
    /// The bytes of text in `jobs`, counted up to [`MIN_PARALLEL_BYTES`].
    bytes: usize,
    /// How many roots had to be shaped.
    count: u64,
    reshaped: Vec<Reshaped>,
}

/// An inline root to shape, taken out of its box.
struct ShapeJob {
    id: BoxId,
    /// The structure it had, see [`BoxTree::put_inline`].
    structure: Option<u64>,
    content: Mutex<ShapeContent>,
}

struct ShapeContent {
    inline: Box<InlineLayout>,
    key: Option<KnownKey>,
}

/// Whether an inline root is up to date or its text must be shaped.
enum Outcome {
    Done,
    /// It must be shaped. Holds its key if that was needed to find out.
    Shape(Option<KnownKey>),
}

impl BoxTree {
    /// Takes the shaped inline layouts out of the tree, for the next one.
    pub(crate) fn into_shaped(self) -> Shaped {
        let mut shaped = Shaped::default();
        for layout_box in self.boxes {
            if let Some(inline) = layout_box.inline {
                shaped.add(*inline);
            }
        }
        shaped
    }

    /// Brings the content of the pending inline roots up to date. Returns the
    /// roots of which only the text changed, and how many were shaped.
    ///
    /// A root that needs shaping first looks for the same text shaped before:
    /// its own, then one in `shaped`, then a recent one. The rest is shaped,
    /// on the workers of `shapers` if there is enough of it.
    pub(super) fn shape_pending(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        viewport: Viewport,
        fonts: &mut FontEnv,
        shaped: Shaped,
        shapers: Option<&mut Shapers>,
    ) -> (Vec<Reshaped>, u64) {
        let mut pending = std::mem::take(&mut self.pending);
        // Each root once, with the most work it needs.
        pending.sort_unstable_by_key(|&(id, refresh)| (id.index(), Reverse(refresh)));
        pending.dedup_by_key(|(id, _)| *id);
        let shapers =
            shapers.filter(|pool| pending.len() >= MIN_PARALLEL_ROOTS && pool.workers() > 1);
        let mut pass = ShapePass {
            dom,
            styles,
            fonts,
            loaded: None,
            shaped,
            collect: shapers.is_some(),
            jobs: Vec::new(),
            bytes: 0,
            count: 0,
            reshaped: Vec::new(),
        };
        for (id, refresh) in pending {
            self.refresh_root(id, refresh, &mut pass);
        }
        let ShapePass {
            fonts,
            loaded,
            jobs,
            bytes,
            count,
            reshaped,
            ..
        } = pass;
        if let (Some(shapers), Some(loaded)) = (shapers, loaded) {
            let parallel = jobs.len() >= MIN_PARALLEL_ROOTS && bytes >= MIN_PARALLEL_BYTES;
            let source = self.source(dom, styles);
            let shape = |item: usize, fonts: &mut FontEnv| {
                let job = &jobs[item];
                let ShapeContent { inline, key } = &mut *job.content.lock().unwrap();
                let first_time = inline.shape_key().is_none();
                inline.shape(source, fonts, &loaded, key.take());
                if parallel && first_time {
                    inline.prepare_lines(source, job.id, viewport.width);
                }
            };
            if parallel {
                shapers.for_each(jobs.len(), fonts, &loaded, shape);
            } else {
                for item in 0..jobs.len() {
                    shape(item, fonts);
                }
            }
            for job in jobs {
                let content = job.content.into_inner().unwrap();
                self.put_inline(job.id, job.structure, content.inline);
            }
        }
        (reshaped, count)
    }

    /// Brings the inline root `id` up to date, or adds it to the jobs of
    /// `pass` to shape.
    fn refresh_root(&mut self, id: BoxId, refresh: Refresh, pass: &mut ShapePass<'_, '_>) {
        let Some(mut inline) = self
            .boxes
            .get_mut(id.index())
            .and_then(|layout_box| layout_box.inline.take())
        else {
            return;
        };
        self.changed.roots.push(id);
        if refresh == Refresh::Reshape {
            let previous = inline.single_measure().filter(|_| self.is_measured(id));
            pass.reshaped.push(Reshaped { id, previous });
        }
        let structure =
            (!self.changed.all && inline.shape_key().is_some()).then(|| inline.structure());
        if let Outcome::Shape(key) = self.reuse_shaped(&mut inline, refresh, pass) {
            let loaded = pass
                .loaded
                .get_or_insert_with(|| loaded_families(pass.fonts));
            pass.count += 1;
            let source = self.source(pass.dom, pass.styles);
            if pass.collect && !loaded.is_empty() {
                if pass.bytes < MIN_PARALLEL_BYTES {
                    pass.bytes += inline.text_len(source);
                }
                pass.jobs.push(ShapeJob {
                    id,
                    structure,
                    content: Mutex::new(ShapeContent { inline, key }),
                });
                return;
            }
            inline.shape(source, pass.fonts, loaded, key);
        }
        self.put_inline(id, structure, inline);
    }

    /// Whether layout measures the box `id` before it lays it out: it is in a
    /// flex container or an out-of-flow box.
    fn is_measured(&self, id: BoxId) -> bool {
        self.self_and_ancestors(id)
            .any(|id| self.get(id).out_of_flow || self.get(id).kind == BoxKind::Flex)
    }

    /// Brings `inline` up to date without shaping, if that is possible.
    fn reuse_shaped(
        &mut self,
        inline: &mut InlineLayout,
        refresh: Refresh,
        pass: &mut ShapePass<'_, '_>,
    ) -> Outcome {
        let (dom, styles) = (pass.dom, pass.styles);
        let was_shaped = inline.shape_key().is_some();
        if refresh == Refresh::Rewalk && was_shaped {
            inline.rewalk(self.source(dom, styles));
            return Outcome::Done;
        }
        // Without a layout to reuse, the workers can build the key.
        if !was_shaped && pass.shaped.is_empty() {
            return Outcome::Shape(None);
        }
        let mut key = KnownKey::new(inline.key(self.source(dom, styles), pass.fonts));
        if inline.shape_key() == Some(key.key()) {
            inline.relist(self.source(dom, styles));
            return Outcome::Done;
        }
        if let Some(old) = pass.shaped.take(key.key()) {
            inline.adopt(old, self.source(dom, styles));
            return Outcome::Done;
        }
        let is_control = style_of(styles, inline.style_node).rare.control.is_some();
        if refresh == Refresh::Reshape && !is_control && inline.reuse_text(self, &mut key) {
            inline.relist(self.source(dom, styles));
            return Outcome::Done;
        }
        Outcome::Shape(Some(key))
    }

    fn source<'a>(&'a self, dom: &'a Dom, styles: &'a Styles) -> ContentSource<'a> {
        ContentSource {
            dom,
            styles,
            boxes: self,
        }
    }

    /// Puts `inline` back into the box `id`. `structure` is the digest of its
    /// [structure](InlineLayout::structure) before, if it had one.
    ///
    /// With another structure the painting order may differ, so all is
    /// painted again. For a box of a new top layer, that layer is enough.
    fn put_inline(&mut self, id: BoxId, structure: Option<u64>, inline: Box<InlineLayout>) {
        if !self.changed.all && structure.is_none_or(|old| old != inline.structure()) {
            self.changed.all = !(self.changed.top_layer && self.in_top_layer(id));
        }
        self.get_mut(id).inline = Some(inline);
    }

    /// Measures the content boxes of the text fields and selects whose font or
    /// labels changed. See [`control_size`].
    pub(super) fn measure_controls(&mut self, styles: &Styles, fonts: &mut FontEnv) {
        let mut controls = std::mem::take(&mut self.controls);
        let mut loaded: Option<Vec<String>> = None;
        controls.retain(|&id, control| {
            let Some(style) = self.get(id).node.and_then(|node| styles.of(node)) else {
                return false;
            };
            let Some(look) = &style.rare.control else {
                return false;
            };
            let mut key = ShapeKey::for_root(fonts);
            key.style(style);
            key.word(look.size);
            key.word(look.rows);
            key.word(u32::from(style.rare.appearance.is_auto()));
            for label in look.labels.iter() {
                key.text(label);
            }
            if control.key == key {
                return true;
            }
            control.key = key;
            let loaded = loaded.get_or_insert_with(|| loaded_families(fonts));
            let size = control_size(style, look, fonts, loaded);
            if control.size != size {
                control.size = size;
                self.invalidate(id);
            }
            true
        });
        self.controls = controls;
    }
}
