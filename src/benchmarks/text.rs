//! The document of 1,000 elements with text: building it, an update without a
//! change, hit tests, one changed text, a resize and the encoding.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::{VIEWPORT, documents::*, limits::*, measure::*};
use crate::{
    Document, Formatters, ImageBase, Location, NodeKind, Parallel, Viewport,
    css::{SheetEntry, Stylesheet},
    html,
    paint::SCENES_BUILT,
    test_support::TestFonts,
};

/// Measures the text document and prints one table.
///
/// | Step | Checked besides the time |
/// | --- | --- |
/// | Source to display list, 50 new documents | |
/// | An update without a change | It does no work |
/// | A hit test of a still pointer | It does no work |
/// | One text that changes through its binding | One binding is evaluated |
/// | A new width of the viewport, without a limit | No text is shaped |
/// | Encoding the whole document | |
/// | One changed text, up to its encoding | Only what changed is encoded |
///
/// The development machine builds the document in about 3.5 ms with the thread
/// pool and in 5.4 ms on one thread. One changed text takes about 21 µs,
/// because its paragraph keeps its size and only the paragraph is painted
/// again.
#[test]
#[ignore]
fn the_text_benchmark_meets_the_performance_targets() {
    let (css, body) = text_benchmark();
    let source = format!(
        "<!DOCTYPE html>\n<html><head><title>Benchmark</title></head><body>{body}</body></html>"
    );
    let mut fonts = TestFonts::ahem();
    let mut line = Line::new();

    // The encoding is measured on a document that one thread shaped. Several
    // threads spread the shaped text over their allocations.
    #[cfg(feature = "plugin")]
    let serial_document = {
        let (document, built) = build(&source, &css, None, &line, &mut fonts);
        println!(
            "source to display list, serial: {:.2?} (median of 50)",
            built.whole.total
        );
        document
    };
    let (mut document, built) = build(&source, &css, compute_pool(), &line, &mut fonts);
    let elements = element_count(&document);
    let rules = css.matches('{').count();
    let items = document.display_list().items.len();

    let unchanged = update_unchanged(&mut document, &mut fonts);
    let hit_tests = hit_test_unchanged(&document);
    let change = change_text(&mut document, &mut line, &mut fonts);
    let resize = change_width(&mut document, &mut fonts);

    println!("text benchmark: {elements} elements, {rules} rules, {items} display items, Ahem");
    println!(
        "source to display list: {:.2?} (median of 50; HTML {:.1?}, CSS {:.1?}, {})",
        built.whole.total,
        built.html,
        built.css,
        built.whole.phases()
    );
    println!("update without a change: {unchanged:.1?} (median of 1,000, no work)");
    println!(
        "hit test, still: {:.2?} (the slowest of 48 points, median of 200 each; the first after painting {:.1?})",
        hit_tests.slowest, hit_tests.first
    );
    println!(
        "one bound text change: {:.1?} (median of 200; {})",
        change.total,
        change.phases()
    );
    println!(
        "viewport width change: {:.1?} (median of 50; {})",
        resize.total,
        resize.phases()
    );
    #[cfg(feature = "plugin")]
    check_encoding(&serial_document, &mut document, &mut line, &mut fonts);

    let (first, still, change) = (built.whole.total, hit_tests.slowest, change.total);
    assert!(
        first <= SOURCE_TO_LIST,
        "source to display list took {first:?}, more than {SOURCE_TO_LIST:?}"
    );
    assert!(
        unchanged < UNCHANGED,
        "an update without a change took {unchanged:?}, not under {UNCHANGED:?}"
    );
    assert!(
        still <= STILL_HIT_TEST,
        "a hit test of a still pointer took {still:?}, more than {STILL_HIT_TEST:?}"
    );
    assert!(
        change <= TEXT_CHANGE,
        "one bound text change took {change:?}, more than {TEXT_CHANGE:?}"
    );
}

/// The median times of building a document from its source.
struct Built {
    /// Parsing the HTML.
    html: Duration,
    /// Parsing the CSS.
    css: Duration,
    /// Everything, with the phases of the update.
    whole: Timed,
}

/// Builds the document 50 times and returns the last one.
fn build(
    source: &str,
    css: &str,
    parallel: Option<Arc<dyn Parallel>>,
    line: &Line,
    fonts: &mut TestFonts,
) -> (Document, Built) {
    let formatters = Formatters::new();
    let mut runs = Vec::new();
    let (mut html_times, mut css_times) = (Vec::new(), Vec::new());
    let mut last = None;
    for _ in 0..50 {
        let begin = Instant::now();
        let parsed = html::parse(source).unwrap();
        let html_time = begin.elapsed();
        let (sheet, diagnostics) = Stylesheet::parse(css, Location::START);
        let css_time = begin.elapsed() - html_time;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let mut document =
            Document::new(parsed.dom).with_binding_locations(parsed.binding_locations);
        document.set_sheets(vec![SheetEntry {
            sheet: Arc::new(sheet),
            conditions: Vec::new(),
            base: ImageBase::Document,
        }]);
        document.set_viewport(VIEWPORT);
        document.set_parallel(parallel.clone());
        let mut timed = timed_update(&mut document, fonts, |document| {
            assert_eq!(document.update_bindings(line, &formatters), Vec::new());
        });
        timed.total = begin.elapsed();
        runs.push(timed);
        html_times.push(html_time);
        css_times.push(css_time);
        last = Some(document);
    }
    let built = Built {
        html: median(&mut html_times),
        css: median(&mut css_times),
        whole: Timed::median(&runs),
    };
    (last.unwrap(), built)
}

fn update_unchanged(document: &mut Document, fonts: &mut TestFonts) -> Duration {
    let work = *document.work();
    let time = median_of(1000, |_| {
        document.update(&mut fonts.env());
    });
    assert_eq!(
        *document.work(),
        work,
        "an update without a change did work"
    );
    time
}

struct HitTests {
    /// The first hit test after painting, which builds the hit grid.
    first: Duration,
    /// The slowest point of a grid over the viewport.
    slowest: Duration,
}

fn hit_test_unchanged(document: &Document) -> HitTests {
    let work = *document.work();
    let scenes = SCENES_BUILT.get();
    let begin = Instant::now();
    std::hint::black_box(document.hit_test(13.0, 7.0));
    let first = begin.elapsed();
    let mut slowest = Duration::ZERO;
    for row in 0..6 {
        for column in 0..8 {
            let (x, y) = (column as f32 * 100.0 + 13.0, row as f32 * 100.0 + 7.0);
            let time = median_of(200, |_| {
                std::hint::black_box(document.hit_test(x, y));
            });
            slowest = slowest.max(time);
        }
    }
    assert_eq!(SCENES_BUILT.get(), scenes, "a hit test built a scene");
    assert_eq!(*document.work(), work, "a hit test did work");
    HitTests { first, slowest }
}

/// Changes the text of the source `line`, 200 times.
fn change_text(document: &mut Document, line: &mut Line, fonts: &mut TestFonts) -> Timed {
    let formatters = Formatters::new();
    let dom = document.dom();
    let paragraph = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("p"))
        .nth(200)
        .unwrap();
    let text = dom.first_child(paragraph).unwrap();
    assert!(matches!(dom.kind(text), Some(NodeKind::Text(_))));
    assert_eq!(dom.text(text), Some("Paragraph 200 has "));
    let evaluated = document.work().evaluated;
    let runs: Vec<_> = (0..200)
        .map(|_| {
            line.change();
            timed_update(document, fonts, |document| {
                document.update_bindings(line, &formatters);
            })
        })
        .collect();
    assert_eq!(document.work().evaluated - evaluated, 200);
    assert_eq!(document.dom().text(text), Some(line.text.as_str()));
    Timed::median(&runs)
}

fn change_width(document: &mut Document, fonts: &mut TestFonts) -> Timed {
    let shaped = document.work().shaped;
    let runs: Vec<_> = (0..50)
        .map(|round| {
            let width = if round % 2 == 0 { 640.0 } else { 800.0 };
            timed_update(document, fonts, |document| {
                document.set_viewport(Viewport { width, ..VIEWPORT });
            })
        })
        .collect();
    assert_eq!(document.work().shaped, shaped, "a width change shaped text");
    Timed::median(&runs)
}

/// Measures the encoding of the whole `serial_document`, and of one changed
/// text in `document`.
#[cfg(feature = "plugin")]
fn check_encoding(
    serial_document: &Document,
    document: &mut Document,
    line: &mut Line,
    fonts: &mut TestFonts,
) {
    use crate::render::{encode::encode, text::GlyphCache};

    let mut glyphs = GlyphCache::default();
    let mut times: Vec<Duration> = (0..50)
        .map(|_| {
            let begin = Instant::now();
            let encoded = encode(serial_document, &mut glyphs, true, &|_| None);
            let elapsed = begin.elapsed();
            assert!(!encoded.batches.is_empty());
            elapsed
        })
        .collect();
    let whole = median(&mut times);
    println!("encode: {whole:.1?} (median of 50)");

    let formatters = Formatters::new();
    let mut encoding = Encoding::with_glyphs(document, glyphs);
    let mut times: Vec<Duration> = (0..200)
        .map(|_| {
            line.change();
            let begin = Instant::now();
            document.update_bindings(line, &formatters);
            document.update(&mut fonts.env());
            let is_patched = encoding.patch(document);
            let elapsed = begin.elapsed();
            assert!(is_patched, "the text change was encoded whole");
            elapsed
        })
        .collect();
    encoding.check(document);
    let change = median(&mut times);
    println!("one bound text change encoded: {change:.1?} (median of 200)");
    assert!(
        whole <= ENCODE,
        "encoding took {whole:?}, more than {ENCODE:?}"
    );
    assert!(
        change <= ENCODED_TEXT_CHANGE,
        "one bound text change with its encoding took {change:?}, more than {ENCODED_TEXT_CHANGE:?}"
    );
}
