//! A focused text field above the document of 1,000 elements with text.

use std::time::Duration;

use super::{documents::*, limits::*, measure::*};
use crate::{Formatters, Input, Key, KeyInput, Modifiers, test_support::TestFonts};

/// Measures editing in the field, up to the display list.
///
/// - Typing one character, or deleting it.
/// - A blink of the caret. It styles, lays out and paints nothing.
#[test]
#[ignore]
fn the_text_field_benchmark_meets_the_performance_targets() {
    let (css, body) = text_benchmark();
    let body = format!("<input id=field size=30 value=abc>{body}");
    let mut document = unbound_document(&page(&body), &css);
    document.set_parallel(compute_pool());
    let mut fonts = TestFonts::ahem();
    document.update(&mut fonts.env());
    let field = document.dom().element_by_id("field").unwrap();
    assert!(document.focus(field));
    document.update(&mut fonts.env());

    let formatters = Formatters::new();
    let backspace = Input::Key(KeyInput {
        key: Key::Backspace,
        code: "Backspace".into(),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::default(),
    });
    let runs: Vec<_> = (0..400)
        .map(|round| {
            let input = if round % 2 == 0 {
                Input::Text("x".into())
            } else {
                backspace.clone()
            };
            let timed = timed_update(&mut document, &mut fonts, |document| {
                send(document, input, &NoSources, &formatters);
            });
            document.take_events();
            timed
        })
        .collect();
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
    let typing = Timed::median(&runs);

    let work = *document.work();
    let blink = median_of(1000, |round| {
        document.set_time(Duration::from_millis(500 * (u64::from(round) + 1)));
        document.update(&mut fonts.env());
    });
    let done = *document.work() - work;
    assert_eq!(
        (done.styled, done.laid_out, done.painted, done.blinked),
        (0, 0, 0, 1000),
        "a blink did more than flip the caret"
    );

    let typed = typing.total;
    println!("text field benchmark: a field above the text benchmark");
    println!(
        "type one character: {typed:.1?} (median of 400, up to the display list; {})",
        typing.phases()
    );
    println!("caret blink: {blink:.2?} (median of 1,000, up to the display list)");
    assert!(
        typed <= TYPE_CHARACTER,
        "typing one character took {typed:?}, more than {TYPE_CHARACTER:?}"
    );
    assert!(
        blink <= CARET_BLINK,
        "a caret blink took {blink:?}, more than {CARET_BLINK:?}"
    );
}
