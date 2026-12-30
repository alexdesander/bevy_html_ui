//! The workers that shape text in parallel.

use std::sync::{Arc, Mutex};

use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride, SourceKind};

use crate::{FontEnv, Parallel};

/// Shapes the texts of a document on a [`Parallel`] hook. Each worker has
/// fonts of its own.
pub(crate) struct Shapers {
    parallel: Arc<dyn Parallel>,
    /// The generation of the fonts that `workers` copied.
    generation: Option<u64>,
    /// Each is built by its worker, when it gets its first item.
    workers: Vec<Mutex<Option<WorkerContext>>>,
}

/// The fonts and the parley scratch space of a worker.
type WorkerContext = (parley::FontContext, parley::LayoutContext<u32>);

impl Shapers {
    pub(crate) fn new(parallel: Arc<dyn Parallel>) -> Self {
        Self {
            parallel,
            generation: None,
            workers: Vec::new(),
        }
    }

    pub(in crate::layout) fn workers(&self) -> usize {
        self.parallel.workers()
    }

    /// Calls `work` for each item below `count`, with the fonts of the worker
    /// it runs on. These are copies of `fonts`, whose families are `loaded`.
    pub(in crate::layout) fn for_each(
        &mut self,
        count: usize,
        fonts: &mut FontEnv,
        loaded: &[String],
        work: impl Fn(usize, &mut FontEnv) + Sync,
    ) {
        let generation = fonts.generation;
        if self.generation != Some(generation) {
            self.workers.clear();
            self.generation = Some(generation);
        }
        self.workers
            .resize_with(self.workers(), || Mutex::new(None));
        let template = &*fonts.fonts;
        let (default_family, languages) = (fonts.default_family, fonts.languages);
        self.parallel.for_each(count, &|item, worker| {
            // If the hook uses a worker twice at a time, the second waits here.
            let mut slot = self.workers[worker].lock().unwrap();
            let (fonts, layout) = slot.get_or_insert_with(|| {
                let mut context = template.clone();
                if let [name] = loaded
                    && let Some(local) = local_collection(&mut context.collection, name)
                {
                    context.collection = local;
                }
                (context, parley::LayoutContext::new())
            });
            work(
                item,
                &mut FontEnv {
                    fonts,
                    layout,
                    generation,
                    default_family,
                    languages,
                },
            );
        });
    }
}

/// A collection for one worker with only the family `name`, if that is a
/// single face in memory without variation axes.
///
/// Workers that share a font also share its reference count, and changing that
/// at the same time slows them down. The new collection has a count of its
/// own. This is safe only if there is a single face: every list of families
/// then ends in it, so the fallback stays the same.
fn local_collection(fonts: &mut Collection, name: &str) -> Option<Collection> {
    let family = fonts.family_by_name(name)?;
    let [face] = family.fonts() else {
        return None;
    };
    let SourceKind::Memory(data) = face.source().kind() else {
        return None;
    };
    let is_font_collection = data.data().starts_with(b"ttcf");
    if is_font_collection || !face.axes().is_empty() {
        return None;
    }
    // The bytes and their id stay the same.
    let data = Blob::from_raw_parts(Arc::new(data.clone()), data.id());
    let mut local = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    let registered = local.register_fonts(
        data,
        Some(FontInfoOverride {
            family_name: Some(family.name()),
            width: Some(face.width()),
            style: Some(face.style()),
            weight: Some(face.weight()),
            axes: None,
        }),
    );
    (!registered.is_empty()).then_some(local)
}
