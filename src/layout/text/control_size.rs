//! The sizes of text fields and selects without a `width` or `height`, which
//! follow from their font as in Chromium.

use parley::PositionedLayoutItem;

use super::{QUANTIZE, TextFonts, text_style};
use crate::{ControlKind, FontEnv, controls::ControlLook, style::ComputedStyle};

/// The size of the content box of a control, in CSS px.
#[derive(Clone, Copy, PartialEq, Default)]
pub(in crate::layout) struct ControlSize {
    pub(in crate::layout) width: f32,
    pub(in crate::layout) height: f32,
    /// The baseline of its inner line, from the top of the content box.
    pub(in crate::layout) baseline: f32,
}

/// The size of the content box of a text field or select of `style`, without
/// sizes of its own.
///
/// - A text field is as wide as `size` average characters, and as tall as a
///   line.
/// - A textarea is as wide as `cols` characters, and as tall as `rows` lines.
///   `look` has both numbers as those of a text field.
/// - A select is as wide as its widest label with room for its arrow, and as
///   tall as a line.
///
/// `loaded` are the font families in `fonts`.
pub(in crate::layout) fn control_size(
    style: &ComputedStyle,
    look: &ControlLook,
    fonts: &mut FontEnv,
    loaded: &[String],
) -> ControlSize {
    let line = measure("0", style, fonts, loaded);
    if look.kind == ControlKind::Select {
        let widest = look
            .labels
            .iter()
            .map(|label| measure(label, style, fonts, loaded).width)
            .fold(0.0, f32::max);
        // Chromium's room for the arrow, and its inner padding, in which layout
        // centers the line.
        let (arrow, padding, above) = if style.rare.appearance.is_auto() {
            (20.0, 2.0, 1.0)
        } else {
            (0.0, 1.0, 0.0)
        };
        return ControlSize {
            width: widest.ceil() + arrow,
            height: line.height + padding,
            baseline: above + line.baseline,
        };
    }
    let character = average_width(&line, || measure("\u{6c34}", style, fonts, loaded));
    ControlSize {
        width: (character.unwrap_or(line.width) * look.size as f32).ceil(),
        height: line.height * look.rows as f32,
        baseline: line.baseline,
    }
}

/// The average character width of the font of `zero`, the text "0".
///
/// As in Chromium, `None` if it is, rounded, as wide as the ideograph U+6C34
/// of the same font. The width of "0" is then taken instead. `ideograph`
/// measures that character.
fn average_width(zero: &MeasuredText, ideograph: impl FnOnce() -> MeasuredText) -> Option<f32> {
    let run = zero.run.as_ref()?;
    let average = run.average?;
    let ideograph = ideograph().run.filter(|other| other.font == run.font);
    ideograph
        .is_none_or(|ideograph| average.round() < ideograph.advance)
        .then_some(average)
}

/// The size of a text on one line.
#[derive(Default)]
struct MeasuredText {
    width: f32,
    height: f32,
    baseline: f32,
    run: Option<FirstRun>,
}

/// The first glyph run of a text.
struct FirstRun {
    /// The id of the font's data, and the index of the font in it.
    font: (u64, u32),
    advance: f32,
    /// The average character width of the font at this size, if it has one.
    average: Option<f32>,
}

fn measure(
    text: &str,
    style: &ComputedStyle,
    fonts: &mut FontEnv,
    loaded: &[String],
) -> MeasuredText {
    if loaded.is_empty() {
        return MeasuredText::default();
    }
    let text_style = text_style(style, 0, TextFonts::new(fonts, loaded));
    let mut builder = fonts
        .layout
        .tree_builder(fonts.fonts, 1.0, QUANTIZE, &text_style);
    builder.push_text(text);
    let mut layout: parley::Layout<u32> = parley::Layout::new();
    builder.build_into(&mut layout);
    layout.break_all_lines(None);
    let line = layout.lines().next();
    let run = line.as_ref().and_then(|line| {
        line.items().find_map(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => {
                let advance = run.advance();
                let run = run.run();
                let font = run.font();
                Some(FirstRun {
                    font: (font.data.id(), font.index),
                    advance,
                    average: average_char_width(font).map(|share| share * run.font_size()),
                })
            }
            _ => None,
        })
    });
    MeasuredText {
        width: layout.full_width(),
        height: layout.height(),
        baseline: line.map_or(0.0, |line| line.metrics().baseline),
        run,
    }
}

/// The average character width of `font` in ems, from its `OS/2` table, as
/// Chromium takes it. `None` if the font has none.
fn average_char_width(font: &parley::FontData) -> Option<f32> {
    let data = font.data.data();
    let u16_at = |at: usize| -> Option<u16> {
        Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]))
    };
    let u32_at = |at: usize| -> Option<u32> {
        Some(u32::from_be_bytes([
            *data.get(at)?,
            *data.get(at + 1)?,
            *data.get(at + 2)?,
            *data.get(at + 3)?,
        ]))
    };
    // A font collection starts with the offset of each font in it.
    let start = if data.get(..4) == Some(b"ttcf") {
        u32_at(12 + 4 * font.index as usize)? as usize
    } else {
        0
    };
    let table_count = u16_at(start + 4)? as usize;
    let table = |tag: &[u8; 4]| -> Option<usize> {
        (0..table_count.min(1024)).find_map(|index| {
            let record = start + 12 + 16 * index;
            (data.get(record..record + 4)? == tag)
                .then(|| u32_at(record + 8))?
                .map(|offset| offset as usize)
        })
    };
    let units_per_em = u16_at(table(b"head")? + 18)?;
    let average = i16::from_be_bytes(u16_at(table(b"OS/2")? + 2)?.to_be_bytes());
    (units_per_em > 0 && average > 0).then(|| f32::from(average) / f32::from(units_per_em))
}
