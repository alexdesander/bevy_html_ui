//! What the benchmarks measure with.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_reflect::PartialReflect;

#[cfg(feature = "plugin")]
use crate::render::{encode, text::GlyphCache};
use crate::{
    Document, Formatters, Input, MemoryClipboard, NodeId, Parallel, Sources, document::PHASES,
    test_support::TestFonts,
};

pub(super) fn median(times: &mut [Duration]) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// Runs `step` `count` times, each time with its number, and returns the median
/// time.
pub(super) fn median_of(count: u32, mut step: impl FnMut(u32)) -> Duration {
    let mut times: Vec<Duration> = (0..count)
        .map(|index| {
            let begin = Instant::now();
            step(index);
            begin.elapsed()
        })
        .collect();
    median(&mut times)
}

/// The phases that [`Document::update`] marks, in order.
const PHASE_NAMES: [&str; 6] = ["styles", "boxes", "shaping", "layout", "placing", "paint"];

/// The time of an update, whole and by phase.
#[derive(Clone, Copy)]
pub(super) struct Timed {
    pub(super) total: Duration,
    phases: [Duration; PHASE_NAMES.len()],
}

impl Timed {
    /// The medians of the whole times and of each phase.
    pub(super) fn median(runs: &[Timed]) -> Timed {
        let median_by = |time: &dyn Fn(&Timed) -> Duration| {
            let mut times: Vec<Duration> = runs.iter().map(time).collect();
            median(&mut times)
        };
        Timed {
            total: median_by(&|run| run.total),
            phases: std::array::from_fn(|index| median_by(&|run| run.phases[index])),
        }
    }

    /// The phases as text, such as `styles 1.2µs, boxes 0.1µs`.
    pub(super) fn phases(&self) -> String {
        PHASE_NAMES
            .iter()
            .zip(&self.phases)
            .map(|(name, time)| format!("{name} {time:.1?}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Starts to note when each phase of an update ends.
pub(super) fn mark_phases() {
    PHASES.with_borrow_mut(|phases| *phases = Some(Vec::new()));
}

/// Stops the marking. Returns `total` with the time of each phase since
/// `start`.
pub(super) fn take_phases(start: Instant, total: Duration) -> Timed {
    let marks = PHASES.with_borrow_mut(Option::take).unwrap();
    let mut phases = [Duration::ZERO; PHASE_NAMES.len()];
    let mut last = start;
    for (name, at) in marks {
        if let Some(index) = PHASE_NAMES.iter().position(|&known| known == name) {
            phases[index] += at - last;
        }
        last = at;
    }
    Timed { total, phases }
}

/// Times `change` together with the update after it.
pub(super) fn timed_update(
    document: &mut Document,
    fonts: &mut TestFonts,
    change: impl FnOnce(&mut Document),
) -> Timed {
    mark_phases();
    let start = Instant::now();
    change(document);
    document.update(&mut fonts.env());
    let total = start.elapsed();
    take_phases(start, total)
}

/// The thread pool that the plugin shapes with. `None` without the plugin.
pub(super) fn compute_pool() -> Option<Arc<dyn Parallel>> {
    #[cfg(feature = "plugin")]
    {
        let pool = bevy::tasks::ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::new);
        Some(Arc::new(crate::plugin::instance::Pool(pool)))
    }
    #[cfg(not(feature = "plugin"))]
    None
}

/// Sources without data.
pub(super) struct NoSources;

impl Sources for NoSources {
    fn revision(&self, _: &str) -> Option<u64> {
        None
    }

    fn value(&self, _: &str) -> Option<&dyn PartialReflect> {
        None
    }
}

/// Gives `document` one input.
pub(super) fn send(
    document: &mut Document,
    input: Input,
    sources: &dyn Sources,
    formatters: &Formatters,
) {
    document.handle(input, sources, formatters, &mut MemoryClipboard::default());
}

/// The number of elements in `document`.
pub(super) fn element_count(document: &Document) -> usize {
    let dom = document.dom();
    dom.descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .count()
}

/// The center of the border box of `node`.
pub(super) fn center(document: &Document, node: NodeId) -> (f32, f32) {
    let rect = document.border_box(node).unwrap();
    (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

/// The data for the GPU of one document. Without the plugin, there is none, and
/// everything here does nothing.
pub(super) struct Encoding {
    #[cfg(feature = "plugin")]
    glyphs: GlyphCache,
    #[cfg(feature = "plugin")]
    encoded: encode::Encoded,
}

#[cfg(feature = "plugin")]
impl Encoding {
    /// Encodes the whole `document`.
    pub(super) fn new(document: &Document) -> Encoding {
        Encoding::with_glyphs(document, GlyphCache::default())
    }

    /// Encodes the whole `document` with glyphs that are cached already.
    pub(super) fn with_glyphs(document: &Document, mut glyphs: GlyphCache) -> Encoding {
        let encoded = encode::encode(document, &mut glyphs, true, &|_| None);
        Encoding { glyphs, encoded }
    }

    /// Encodes the whole `document` again.
    pub(super) fn rebuild(&mut self, document: &Document) {
        self.encoded = encode::encode(document, &mut self.glyphs, true, &|_| None);
    }

    /// Encodes only what changed since the last call. Returns false if that is
    /// not possible.
    pub(super) fn patch(&mut self, document: &Document) -> bool {
        encode::patch(&mut self.encoded, document, &mut self.glyphs, true, &|_| {
            None
        })
    }

    /// Whether the encoding is of the display list that `document` has.
    pub(super) fn is_current(&self, document: &Document) -> bool {
        self.encoded.revision == document.display_list().revision
    }

    /// Checks that the changed encoding equals a whole one.
    pub(super) fn check(&mut self, document: &Document) {
        let whole = encode::encode(document, &mut self.glyphs, true, &|_| None);
        assert_eq!(self.encoded, whole);
    }
}

#[cfg(not(feature = "plugin"))]
impl Encoding {
    pub(super) fn new(_: &Document) -> Encoding {
        Encoding {}
    }

    pub(super) fn rebuild(&mut self, _: &Document) {}

    pub(super) fn patch(&mut self, _: &Document) -> bool {
        true
    }

    pub(super) fn is_current(&self, _: &Document) -> bool {
        true
    }

    pub(super) fn check(&mut self, _: &Document) {}
}

impl Encoding {
    /// Encodes only what changed if that is possible, and everything otherwise.
    /// Returns whether it was possible.
    pub(super) fn update(&mut self, document: &Document) -> bool {
        let is_patched = self.patch(document);
        if !is_patched {
            self.rebuild(document);
        }
        is_patched
    }
}
