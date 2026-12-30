//! Shaping and line breaking on the workers, which must equal the serial ones.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use super::*;
use crate::{
    dump,
    test_support::{Random, TestFonts, sheet},
};

#[test]
fn parallel_shaping_matches_serial_across_edits_and_font_changes() {
    let pool = Threads::new(4);
    let mut short = new_document("", &"<p>x</p>".repeat(80), VIEWPORT);
    short.set_parallel(Some(pool.clone()));
    short.lay_out();
    assert_eq!(short.work().shaped, 80);
    assert_eq!(pool.calls(), 0);

    let mut random = Random::new(117);
    for _ in 0..8 {
        let mut body = String::new();
        for _ in 0..80 {
            let words = random.pick(&["abc def", "x\ty z", "שלום", "a<br>b", "é é"]);
            let inner = random.pick(&["<b>bold</b>", "<i>box</i>", "extra text"]);
            let width = 60 + random.below(240);
            body.push_str(&format!(
                "<p style='width:{width}px'>start {words} {inner} end</p>"
            ));
        }
        let css = "body { font: 12px Ahem; white-space: pre-wrap } i { display: inline-block } b { padding: 2px }";
        let mut serial = new_document(css, &body, VIEWPORT);
        let mut parallel = Document::new(serial.dom().clone());
        parallel.set_sheets(vec![sheet(css)]);
        parallel.set_viewport(VIEWPORT);
        let pool = Threads::new(4);
        parallel.set_parallel(Some(pool.clone()));
        let text = serial
            .dom()
            .descendants(serial.dom().root())
            .find(|&node| serial.dom().text(node).is_some())
            .unwrap();
        let mut fonts = TestFonts::ahem();
        for step in 0..4 {
            if step == 2 {
                fonts = TestFonts::ahem();
                fonts.generation = 2;
            }
            if step == 3 {
                parallel.set_parallel(None);
                fonts.generation = 3;
            }
            for doc in [&mut serial, &mut parallel] {
                if step == 1 {
                    doc.dom_mut().set_text(text, "changed").unwrap();
                }
                assert!(doc.update(&mut fonts.env()).is_empty());
            }
            assert_eq!(pool.calls(), [1, 1, 2, 2][step]);
            assert_same_layout(&serial, &parallel, &format!("step {step}"));
        }
    }
}

/// A fork-join hook on scoped threads that counts its calls.
pub(super) struct Threads {
    workers: usize,
    calls: AtomicUsize,
}

impl Threads {
    pub(super) fn new(workers: usize) -> Arc<Threads> {
        Arc::new(Threads {
            workers,
            calls: AtomicUsize::new(0),
        })
    }

    pub(super) fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}

impl crate::Parallel for Threads {
    fn workers(&self) -> usize {
        self.workers
    }

    fn for_each(&self, count: usize, work: &(dyn Fn(usize, usize) + Sync)) {
        self.calls.fetch_add(1, Ordering::Relaxed);
        std::thread::scope(|scope| {
            for worker in 0..self.workers {
                scope.spawn(move || {
                    for item in (worker..count).step_by(self.workers) {
                        work(item, worker);
                    }
                });
            }
        });
    }
}

/// Asserts that two documents laid out the same text have the same
/// boxes, the same fonts and syntheses in their runs, and the same
/// display list.
fn assert_same_layout(serial: &Document, parallel: &Document, case: &str) {
    assert_eq!(serial.display_list(), parallel.display_list(), "{case}");
    assert_eq!(
        dump::display_list(serial),
        dump::display_list(parallel),
        "{case}"
    );
    assert_eq!(serial.boxes.boxes.len(), parallel.boxes.boxes.len());
    for (a, b) in serial.boxes.boxes.iter().zip(&parallel.boxes.boxes) {
        assert_eq!(a.layout, b.layout, "{case}");
        assert_eq!(a.rect, b.rect, "{case}");
        let fonts = |b: &LayoutBox| {
            b.inline
                .iter()
                .flat_map(|i| i.text_runs())
                .map(|(_, run)| {
                    let run = run.glyph_run.run();
                    let font = run.font();
                    let coords = run.normalized_coords().to_vec();
                    (font.data.id(), font.index, run.synthesis(), coords)
                })
                .collect::<Vec<_>>()
        };
        assert!(fonts(a) == fonts(b), "{case}: other fonts");
    }
}

#[test]
fn lines_broken_on_the_workers_equal_serial_ones_for_auto_widths_and_flex_items() {
    let words = [
        "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor",
        "incididunt ut labore et dolore magna aliqua ut enim ad minim veniam quis nostrud",
        "exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat duis aute",
        "short",
        "שלום עולם and more words to wrap over the line again and again and again",
    ];
    let mut random = Random::new(311);
    for case in 0..12 {
        let mut body = String::new();
        for _ in 0..48 {
            let text = random.pick(&words);
            let (m, p, b) = (random.below(40), random.below(30), random.below(6));
            let align = random.pick(&["start", "end", "center", "left", "right"]);
            let item = match random.below(13) {
                0 => format!("<p>{text}</p>"),
                1 => format!(
                    "<div style='margin: 0 {m}px; padding: 0 {p}px; border: {b}px solid'>\
                     <p style='text-align: {align}'>{text}</p></div>"
                ),
                2 => format!(
                    "<div style='margin-left: {m}%; padding-right: {p}%'><p>{text}</p></div>"
                ),
                3 => format!(
                    "<div style='display: flex'><span>{text}</span>\
                     <p style='flex: 1; text-align: {align}'>{text}</p></div>"
                ),
                4 => format!(
                    "<div style='display: flex; flex-direction: column'><p>{text}</p></div>"
                ),
                5 => format!("<p style='max-width: {}px'>{text}</p>", 100 + m * 5),
                6 => format!("<p style='min-width: 900px'>{text}</p>"),
                7 => format!("<p><b style='padding: 0 {p}px'>bold</b> {text}</p>"),
                8 => format!("<p><span>plain</span> {text} <i>box</i></p>"),
                9 => format!("<p style='text-align: justify'>{text} {text}</p>"),
                10 => format!("<div style='width: {}px'><p>{text}</p></div>", 200 + m * 4),
                11 => {
                    format!("<div style='overflow: scroll; height: 40px'><p>{text}</p></div>")
                }
                _ => {
                    format!("<p style='white-space: nowrap; letter-spacing: {b}px'>{text}</p>")
                }
            };
            body.push_str(&item);
        }
        let css = format!(
            "body {{ font: 12px Ahem; margin: 0 {}px }} i {{ display: inline-block }} {}",
            random.below(20),
            random.pick(&["", "html { overflow-y: scroll }", "p { margin: 0 3px }"])
        );
        let viewport = Viewport {
            width: 500.0 + random.below(400) as f32,
            ..VIEWPORT
        };
        let mut serial = new_document(&css, &body, viewport);
        let mut parallel = Document::new(serial.dom().clone());
        parallel.set_sheets(vec![sheet(&css)]);
        parallel.set_viewport(viewport);
        let pool = Threads::new(3);
        parallel.set_parallel(Some(pool.clone()));
        let mut fonts = TestFonts::ahem();
        for step in 0..2 {
            for doc in [&mut serial, &mut parallel] {
                if step == 1 {
                    doc.set_viewport(Viewport {
                        width: viewport.width - 37.0,
                        ..viewport
                    });
                }
                assert!(doc.update(&mut fonts.env()).is_empty());
            }
            assert_eq!(pool.calls(), 1);
            assert_eq!(serial.work(), parallel.work(), "{case}");
            assert_same_layout(&serial, &parallel, &format!("{case} {step}: {body}"));
        }
    }
}

#[test]
fn shaping_stays_on_the_calling_thread_with_few_roots_or_one_worker() {
    let text = "words enough to pass the length a batch needs ".repeat(4);
    let mut fonts = TestFonts::ahem();
    for (roots, workers, calls) in [(31, 4, 0), (32, 1, 0), (32, 4, 1), (64, 2, 1)] {
        let body = format!("<p>{text}</p>").repeat(roots);
        let mut document = new_document("body { font: 12px Ahem }", &body, VIEWPORT);
        let pool = Threads::new(workers);
        document.set_parallel(Some(pool.clone()));
        assert!(document.update(&mut fonts.env()).is_empty());
        assert_eq!(document.work().shaped, roots as u64);
        assert_eq!(pool.calls(), calls, "{roots} roots, {workers} workers");
    }
}

/// The plugin's fonts: generic families, several families, a variable
/// font, and families under a name of the caller's choosing.
#[cfg(feature = "plugin")]
#[test]
fn parallel_shaping_matches_serial_with_the_plugins_fonts() {
    use crate::Fonts;
    let loads: [&[(Option<&str>, &'static [u8])]; 5] = [
        &[(None, font_test_data::AHEM)],
        &[(Some("Custom"), font_test_data::TINOS_SUBSET)],
        &[
            (None, font_test_data::AHEM),
            (None, font_test_data::TINOS_SUBSET),
        ],
        &[(None, font_test_data::CANTARELL_VF_TRIMMED)],
        &[(None, font_test_data::NOTO_SANS_JP_CFF)],
    ];
    let mut random = Random::new(907);
    for (case, loads) in loads.iter().enumerate() {
        let mut fonts = Fonts::default();
        for &(name, data) in *loads {
            match name {
                Some(name) => fonts.load_as(name, data).unwrap(),
                None => fonts.load(data).unwrap(),
            };
        }
        let families: Vec<String> = fonts.families().map(str::to_owned).collect();
        let mut body = String::new();
        for _ in 0..40 {
            let own = &families[random.below(families.len())];
            let family = random.pick(&[
                "serif",
                "sans-serif",
                "monospace",
                "Missing",
                "Missing, monospace",
                own,
            ]);
            let weight = random.pick(&["400", "700", "900"]);
            let style = random.pick(&["normal", "italic"]);
            let text = random.pick(&[
                "The quick brown fox jumps over the lazy dog",
                "שלום עולם é ü ß 日本語 テキスト",
                "fi fl ffi 0123456789 émoji 😀",
            ]);
            body.push_str(&format!(
                "<p style='font-family: {family}; font-weight: {weight}; \
                 font-style: {style}'>{text} <b>{text}</b></p>"
            ));
        }
        let css = "body { font-size: 14px }";
        let mut serial = new_document(css, &body, VIEWPORT);
        let mut parallel = Document::new(serial.dom().clone());
        parallel.set_sheets(vec![sheet(css)]);
        parallel.set_viewport(VIEWPORT);
        let pool = Threads::new(4);
        parallel.set_parallel(Some(pool.clone()));
        let generation = fonts.generation();
        let mut layout = parley::LayoutContext::new();
        for doc in [&mut serial, &mut parallel] {
            let diagnostics = doc.update(&mut crate::FontEnv {
                fonts: fonts.parts().0,
                default_family: "",
                languages: &Default::default(),
                layout: &mut layout,
                generation,
            });
            assert!(diagnostics.is_empty());
        }
        assert_eq!(pool.calls(), 1, "{case}");
        assert_same_layout(&serial, &parallel, &format!("{case}: {body}"));
    }
}
