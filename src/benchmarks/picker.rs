//! The picker of a `<select>` above the document of 1,000 elements with text.

use super::{documents::*, limits::*, measure::*};
use crate::{Button, Document, ElementState, Formatters, Input, test_support::TestFonts};

/// Measures the update that shows a picker with 20 options, after a press on
/// the closed select. Then a press outside closes it again, which has no limit.
#[test]
#[ignore]
fn the_picker_benchmark_meets_the_performance_targets() {
    let (css, body) = text_benchmark();
    let css = format!("{css} #s {{ position: absolute; left: 0; top: 0; margin: 0 }}");
    let options: String = (0..20)
        .map(|index| format!("<option>Option {index}</option>"))
        .collect();
    let source = page(&format!("<select id=s>{options}</select>{body}"));
    let mut fonts = TestFonts::ahem();
    let mut document = updated_document(&source, &css, &mut fonts);
    let select = document.dom().element_by_id("s").unwrap();

    let mut openings = Vec::new();
    let mut closings = Vec::new();
    for _ in 0..100 {
        click(&mut document, 5.0, 5.0);
        openings.push(timed_update(&mut document, &mut fonts, |_| {}));
        assert!(document.dom().state(select).contains(ElementState::OPEN));
        click(&mut document, 790.0, 590.0);
        closings.push(timed_update(&mut document, &mut fonts, |_| {}));
        document.take_events();
    }
    let (opening, closing) = (Timed::median(&openings), Timed::median(&closings));

    let open = opening.total;
    println!(
        "open picker: {open:.1?} ({}; median of 100, 20 options, up to the display list)",
        opening.phases()
    );
    println!("close picker: {:.1?} ({})", closing.total, closing.phases());
    assert!(
        open <= PICKER_OPEN,
        "opening the picker took {open:?}, more than {PICKER_OPEN:?}"
    );
}

/// Presses and releases the primary button at a point.
fn click(document: &mut Document, x: f32, y: f32) {
    let formatters = Formatters::new();
    let button = Button::Primary;
    let down = Input::PointerDown {
        x,
        y,
        button,
        clicks: 1,
    };
    send(document, down, &NoSources, &formatters);
    let up = Input::PointerUp { x, y, button };
    send(document, up, &NoSources, &formatters);
}
