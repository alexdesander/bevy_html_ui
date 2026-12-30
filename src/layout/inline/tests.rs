//! Where carets are in text fields.

use std::sync::Arc;

use parley::{
    Affinity::{Downstream, Upstream},
    BreakReason,
    fontique::Blob,
};

use super::{lines::SLACK, *};
use crate::{
    Document, Viewport,
    test_support::{TestFonts, new_document},
};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
    scale: 1.0,
};

/// The line of the text field with the id `t`.
fn field_inline(document: &Document) -> &InlineLayout {
    let field = document.dom().element_by_id("t").unwrap();
    let root = document.field_root(field).unwrap();
    document.boxes.inline(root).unwrap()
}

#[test]
fn carets_are_where_parleys_cursor_puts_them_unless_right_to_left_text_has_lines() {
    let mut fonts = TestFonts::ahem();
    // Ahem has no ligatures: this font has the ones of "ffi" and "fi".
    let ligatures = Blob::new(Arc::new(font_test_data::NOTOSERIF_AUTOHINT_SHAPING));
    fonts.fonts.collection.register_fonts(ligatures, None);
    let mut ligated = false;
    for value in [
        "",
        "office fi",
        "e\u{301}a\u{308}\u{323}x",
        "👩‍👩‍👧‍👦 🇦🇹🇩🇪👍🏽",
        "a\tb\t\tc\t",
        "ab cd      efghij k   ",
        "\n",
        "ab\n",
        "ab\n\ncd  \n\n",
        "ab אבג 12 ד (cd)",
    ] {
        for style in [
            "",
            "letter-spacing: 3px",
            "text-align: center",
            "text-align: right",
            "white-space: pre",
            "line-height: 40px",
            "line-height: 7px",
        ] {
            let style = format!("style='font: 20px Noto Serif, Ahem; {style}'");
            let text = value.replace('\n', "&#10;").replace('\t', "&#9;");
            for body in [
                format!("<input id=t value='{text}' {style}>"),
                format!("<input id=t type=password value='{text}' {style}>"),
                format!("<input id=t placeholder='{text}' {style}>"),
                format!("<textarea id=t cols=6 {style}>&#10;{text}</textarea>"),
                format!("<textarea id=t cols=60 {style}>&#10;{text}</textarea>"),
                format!("<textarea id=t cols=6 placeholder='{text}' {style}></textarea>"),
            ] {
                if value.contains('א') && body.starts_with("<textarea") {
                    continue;
                }
                let mut document = new_document("", &body, VIEWPORT);
                document.update(&mut fonts.env());
                let inline = field_inline(&document);
                let layout = &inline.shaped.layout;
                ligated |= layout
                    .lines()
                    .flat_map(|line| line.runs())
                    .flat_map(|run| run.clusters())
                    .any(|cluster| cluster.is_ligature_continuation());
                let (ox, oy) = inline.placed.offset;
                for index in 0..=inline.shaped.text.len() {
                    for affinity in [Upstream, Downstream] {
                        let at = format!("{body} at {index} {affinity:?}");
                        let caret = inline.caret(index, affinity, 1.0).expect(&at);
                        let expected = inline.field_cursor(index, affinity).geometry(layout, 1.0);
                        let middle = ((expected.y0 + expected.y1) / 2.0) as f32;
                        let line = inline
                            .placed
                            .frames
                            .iter()
                            .rfind(|frame| frame.top - frame.delta <= middle)
                            .unwrap();
                        // A textarea's caret stays inside its line where white space hangs.
                        let mut x = expected.x0 as f32;
                        if let Some((Constraint::Width(room), _)) = inline.placed.broken
                            && body.starts_with("<textarea")
                        {
                            let overflows = line.content_end > room + 2.0 * SLACK;
                            let end = if overflows { line.content_end } else { room };
                            x = x.min(end - 1.0);
                        }
                        let y = expected.y0 as f32 + line.delta;
                        let height = (expected.y1 - expected.y0) as f32;
                        for (is, was) in
                            [(caret.x, ox + x), (caret.y, oy + y), (caret.height, height)]
                        {
                            assert!((is - was).abs() < 0.01, "{at}: {is}, expected {was}");
                        }
                    }
                }
            }
        }
    }
    assert!(ligated);
}

#[test]
fn carets_in_mixed_direction_text_stay_on_the_line_of_their_offset() {
    let mut fonts = TestFonts::ahem();
    for value in [
        "אבג דה\nab אבג\nאב cd\nxy",
        "ab אבגד הוז cd אב\n",
        "אב 12 גד",
        "אב\n\nגד\n\n",
        "(אב)   \n[cd] ה  ",
        "a\u{202e}bcd ef\u{202c}g",
        "مرحبا لا عالم abc",
    ] {
        for style in [
            "",
            "text-align: center",
            "text-align: right",
            "white-space: pre",
        ] {
            for cols in [5, 60] {
                let body = format!(
                    "<textarea id=t cols={cols} style='font: 20px Ahem; {style}'>{value}</textarea>"
                );
                let mut document = new_document("", &body, VIEWPORT);
                document.update(&mut fonts.env());
                let inline = field_inline(&document);
                let layout = &inline.shaped.layout;
                let (ox, oy) = inline.placed.offset;
                let ends = value.char_indices().map(|(at, _)| at).chain([value.len()]);
                for index in ends {
                    for affinity in [Upstream, Downstream] {
                        let at = format!("{body} at {index} {affinity:?}");
                        let mut line = layout
                            .lines()
                            .take_while(|line| line.text_range().start <= index)
                            .count()
                            - 1;
                        let start = layout.get(line).unwrap().text_range().start;
                        if affinity == Upstream
                            && index == start
                            && line > 0
                            && layout.get(line - 1).unwrap().break_reason() != BreakReason::Explicit
                        {
                            line -= 1;
                        }
                        let frame = inline.placed.frames[line];
                        let metrics = layout.get(line).unwrap().metrics();
                        let caret = inline.caret(index, affinity, 1.0).expect(&at);
                        assert_eq!(caret.y - oy, frame.top, "{at}");
                        assert_eq!(caret.height, 20.0, "{at}");
                        let left = metrics.offset + metrics.inline_min_coord;
                        let right = left + metrics.advance;
                        // A pixel more, for the caret kept inside the textarea.
                        assert!(
                            (left - 1.01..=right + 0.01).contains(&(caret.x - ox)),
                            "{at}: {caret:?} outside {left}..{right}"
                        );
                    }
                }
            }
        }
    }
}
