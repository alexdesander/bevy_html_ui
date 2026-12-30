//! Dragging a range slider above the document of 1,000 elements with text.

use std::time::{Duration, Instant};

use bevy_reflect::{PartialReflect, Reflect};

use super::{documents::*, limits::*, measure::*};
use crate::{Button, Document, Formatters, Input, Sources, Work, test_support::TestFonts};

/// The place of the slider. It is 400 px wide, so its thumb is at 200 px for
/// the value 50.
const SLIDER_CSS: &str = "#r { position: absolute; left: 0; top: 0; margin: 0; width: 400px }";

/// Measures one step of the drag: a pointer move that changes the value, up to
/// the encoding. It lays nothing out.
#[test]
#[ignore]
fn the_slider_benchmark_meets_the_performance_targets() {
    let (css, body) = text_benchmark();
    let css = format!("{css} {SLIDER_CSS}");
    let source = page(&format!("<input type=range id=r step=any>{body}"));
    let mut fonts = TestFonts::ahem();
    let mut document = updated_document(&source, &css, &mut fonts);
    let formatters = Formatters::new();
    grab_thumb(&mut document, &NoSources, &formatters, &mut fonts);

    let mut encoding = Encoding::new(&document);
    let work = *document.work();
    let mut times: Vec<Duration> = (0..200)
        .map(|index| {
            let input = drag_to(index);
            let begin = Instant::now();
            send(&mut document, input, &NoSources, &formatters);
            document.update(&mut fonts.env());
            encoding.update(&document);
            let elapsed = begin.elapsed();
            document.take_events();
            elapsed
        })
        .collect();
    check_only_painted("a slider step", *document.work() - work);
    let slider = document.dom().element_by_id("r").unwrap();
    assert_ne!(document.dom().value(slider).as_deref(), Some("50"));
    encoding.check(&document);

    let step = median(&mut times);
    println!(
        "slider step: {step:.1?} (median of 200, up to {}; nothing laid out)",
        if cfg!(feature = "plugin") {
            "the GPU data"
        } else {
            "the display list"
        }
    );
    assert!(
        step <= SLIDER_STEP,
        "a slider step took {step:?}, more than {SLIDER_STEP:?}"
    );
}

#[derive(Reflect)]
struct Audio {
    volume: f64,
}

/// The source `audio`. Its revision changes with each write.
struct AudioSource {
    audio: Audio,
    revision: u64,
}

impl Sources for AudioSource {
    fn revision(&self, name: &str) -> Option<u64> {
        (name == "audio").then_some(self.revision)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        (name == "audio").then_some(&self.audio as &dyn PartialReflect)
    }
}

/// Measures the same step while the slider is bound to `audio.volume` both
/// ways. The write into the data and the reading of the bindings are included.
#[test]
#[ignore]
fn the_two_way_bound_slider_benchmark_meets_the_performance_targets() {
    let (css, body) = text_benchmark();
    let css = format!("{css} {SLIDER_CSS}");
    let source = page(&format!(
        "<input type=range id=r step=any data-value=\"audio.volume\">{body}"
    ));
    let mut fonts = TestFonts::ahem();
    let mut document = new_document(&source, &css);
    let formatters = Formatters::new();
    let mut data = AudioSource {
        audio: Audio { volume: 50.0 },
        revision: 1,
    };
    // The binding of the text document reads `line`, which is missing here.
    let diagnostics = document.update_bindings(&data, &formatters);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    document.update(&mut fonts.env());
    grab_thumb(&mut document, &data, &formatters, &mut fonts);

    let mut encoding = Encoding::new(&document);
    let work = *document.work();
    let mut times: Vec<Duration> = (0..200)
        .map(|index| {
            let input = drag_to(index);
            let begin = Instant::now();
            send(&mut document, input, &data, &formatters);
            for write in document.take_writes() {
                let result = write.apply(&mut data.audio);
                if result.is_ok() {
                    data.revision += 1;
                }
                document.report_write(&write, result);
            }
            document.update_bindings(&data, &formatters);
            document.update(&mut fonts.env());
            encoding.update(&document);
            let elapsed = begin.elapsed();
            document.take_events();
            elapsed
        })
        .collect();
    let work = *document.work() - work;
    check_only_painted("a bound slider step", work);
    assert_eq!(work.evaluated, 200, "a write was not read back");
    let slider = document.dom().element_by_id("r").unwrap();
    let shown = document.dom().value(slider).unwrap();
    assert_eq!(shown.parse::<f64>().unwrap(), data.audio.volume);
    assert_ne!(data.audio.volume, 50.0);
    encoding.check(&document);

    let step = median(&mut times);
    println!(
        "slider step, two-way bound: {step:.1?} (median of 200, write and bindings included; nothing laid out)"
    );
    assert!(
        step <= BOUND_SLIDER_STEP,
        "a two-way bound slider step took {step:?}, more than {BOUND_SLIDER_STEP:?}"
    );
}

/// Presses on the thumb, which is at the value 50, and updates the document.
fn grab_thumb(
    document: &mut Document,
    sources: &dyn Sources,
    formatters: &Formatters,
    fonts: &mut TestFonts,
) {
    let press = Input::PointerDown {
        x: 200.0,
        y: 8.0,
        button: Button::Primary,
        clicks: 1,
    };
    send(document, press, sources, formatters);
    document.update(&mut fonts.env());
}

/// The pointer move of step `index`, which gives the slider another value.
fn drag_to(index: usize) -> Input {
    Input::PointerMove {
        x: 100.0 + (index % 50) as f32 * 4.0,
        y: 8.0,
    }
}

/// Checks that `work`, of 200 updates, painted in each and laid nothing out.
fn check_only_painted(what: &str, work: Work) {
    assert_eq!((work.boxed, work.laid_out), (0, 0), "{what} laid out");
    assert_eq!(work.painted, 200, "{what} did not paint");
}
