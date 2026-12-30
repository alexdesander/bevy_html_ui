//! Dumps the display list of a document.

use std::{collections::HashMap, fmt::Write};

use super::format::{self, color, number, numbers, quote};
use crate::{
    Document, ImageBase, Owner, Rect,
    layout::{BoxId, DecorationLine},
    paint::{
        Clip, Gradient, GradientLine, InlineKey, Item, Paint, PaintedDecoration, PaintedRun, Radii,
        TextRuns, Tiling,
    },
};

/// Dumps the display list of the last [`update`](Document::update): one line
/// for each clip, then one for each transform, then one for each item. All
/// places are in pixels.
///
/// The lines are:
///
/// ```text
/// clip <index> <rect> [radii <radii>] [transform <index>] [in <clip around it>]
/// transform <index> <six numbers>
/// fill <element> <rect> <color>
/// image <element> <rect> tile <rect> spacing <x> <y> repeat <x> <y> <paint> [source <rect>]
/// border <element> <rect> widths <four sides> colors <four sides>
/// shadow <element> <rect> shape <rect> [corners <radii>] blur <blur> <color>
/// inset-shadow <the same>
/// text <element> <x> <y> scale <pixels per CSS px>
/// group <element> <opacity>
/// fade <element> <opacity>
/// end
/// ```
///
/// `[radii <radii>] [clip <index>] [transform <index>]` follows each item except
/// the last three. What is in brackets is left out if it does not apply. The
/// parts are:
///
/// - `<element>` is the tag, with `#id` if there is one and the name of the
///   pseudo-element, such as `div#a::before`. The parts of a scrollbar have
///   names such as `::-webkit-scrollbar-thumb`.
/// - `<rect>` is `x y width height`.
/// - `<radii>` are the eight radii of the corners, from the top left one on in
///   the order of the clock, each horizontal and then vertical. They are left
///   out if no corner is round.
/// - The four sides are top, right, bottom and left.
/// - `<color>` is `#rrggbbaa`.
/// - `<paint>` is one of:
///   - a color,
///   - `linear` with the start and the end, then the offset and color of each
///     stop,
///   - `radial` with the center and the two radii, then the stops,
///   - `file "<url>" [from "<sheet>"] [pixelated]`. The sheet is what the URL is
///     relative to, if that is not the document.
/// - `source` is the part of a file that a tile shows.
/// - `group` starts the items of an element that fades as one picture, and
///   `fade` those of one whose items fade one by one. `end` ends them.
///
/// A text item goes on with `:` and its runs, with `;` between them:
///
/// ```text
/// "<text>" <x> <y> <width> <font size> <color> [selected <color> <spans>] [<line> <color> <top> <thickness>]
/// ```
///
/// - `<x> <y>` is the start of the baseline. It is on whole pixels, unless a
///   transform does more than move the text by whole pixels.
/// - `<spans>` are the start and end of each selected part.
/// - `<line>` is `underline` or `line-through`. There can be several. Their
///   places are whole pixels.
pub fn display_list(document: &Document) -> String {
    let list = document.display_list();
    let mut dump = ListDump {
        out: String::new(),
        document,
        text_runs: HashMap::new(),
    };
    for (index, clip) in list.clips.iter().enumerate() {
        dump.clip(index, clip);
    }
    for (index, transform) in list.transforms.iter().enumerate() {
        let _ = writeln!(dump.out, "transform {index} {}", numbers(transform.0));
    }
    for item in &list.items {
        dump.item(item);
        dump.out.push('\n');
    }
    dump.out
}

/// Writes a display list.
struct ListDump<'a> {
    out: String,
    document: &'a Document,
    /// The glyph runs of the inline roots so far. An inline root can have
    /// several text items.
    text_runs: HashMap<BoxId, TextRuns<'a>>,
}

impl ListDump<'_> {
    fn clip(&mut self, index: usize, clip: &Clip) {
        let _ = write!(self.out, "clip {index} {}", format::rect(clip.rect));
        self.radii("radii", &clip.radii);
        self.index("transform", clip.transform);
        self.index("in", clip.parent);
        self.out.push('\n');
    }

    fn item(&mut self, item: &Item) {
        match item {
            Item::BeginGroup {
                node,
                opacity,
                picture,
            } => {
                let kind = if *picture { "group" } else { "fade" };
                let opacity = self.document.display_list().opacities[*opacity as usize];
                self.name(kind, *node);
                let _ = write!(self.out, " {opacity}");
            }
            Item::EndGroup => self.out.push_str("end"),
            Item::Fill {
                node,
                rect,
                radii,
                color: fill,
                ..
            } => {
                self.name_and_rect("fill", *node, *rect);
                let _ = write!(self.out, " {}", color(*fill));
                self.end(item, radii);
            }
            Item::Image {
                node,
                rect,
                radii,
                paint,
                tiling,
                source,
                ..
            } => {
                self.name_and_rect("image", *node, *rect);
                self.tiling(tiling);
                self.paint(paint);
                if let Some(source) = source {
                    let _ = write!(self.out, " source {}", format::rect(*source));
                }
                self.end(item, radii);
            }
            Item::Border {
                node,
                rect,
                radii,
                widths,
                colors,
                ..
            } => {
                self.name_and_rect("border", *node, *rect);
                let widths = numbers(*widths);
                let colors = colors.map(color).join(" ");
                let _ = write!(self.out, " widths {widths} colors {colors}");
                self.end(item, radii);
            }
            Item::Shadow {
                node,
                rect,
                radii,
                shape,
                blur,
                color: shadow,
                inset,
                ..
            } => {
                let kind = if *inset { "inset-shadow" } else { "shadow" };
                self.name_and_rect(kind, *node, *rect);
                let _ = write!(self.out, " shape {}", format::rect(shape.rect));
                self.radii("corners", &shape.radii);
                let _ = write!(self.out, " blur {} {}", number(*blur), color(*shadow));
                self.end(item, radii);
            }
            Item::Text {
                node,
                inline,
                origin,
                ..
            } => {
                self.name("text", *node);
                let scale = number(self.document.viewport().scale);
                let _ = write!(self.out, " {} scale {scale}", numbers([origin.0, origin.1]));
                self.end(item, &Radii::default());
                self.out.push(':');
                self.runs(item, *inline, *origin);
            }
        }
    }

    /// Starts the line of an item of `node`.
    fn name(&mut self, kind: &str, node: Owner) {
        let _ = write!(
            self.out,
            "{kind} {}",
            format::owner(self.document.dom(), node)
        );
    }

    fn name_and_rect(&mut self, kind: &str, node: Owner, rect: Rect) {
        self.name(kind, node);
        let _ = write!(self.out, " {}", format::rect(rect));
    }

    /// Writes the radii, clip and transform of `item`.
    fn end(&mut self, item: &Item, radii: &Radii) {
        self.radii("radii", radii);
        self.index("clip", item.clip());
        self.index("transform", item.transform());
    }

    /// Writes ` name` and the eight `radii`, if a corner is round.
    fn radii(&mut self, name: &str, radii: &Radii) {
        if !radii.is_zero() {
            let corners = [
                radii.top_left,
                radii.top_right,
                radii.bottom_right,
                radii.bottom_left,
            ];
            let _ = write!(self.out, " {name} {}", numbers(corners.concat()));
        }
    }

    /// Writes ` name index`, if there is an index.
    fn index(&mut self, name: &str, index: Option<u32>) {
        if let Some(index) = index {
            let _ = write!(self.out, " {name} {index}");
        }
    }

    fn tiling(&mut self, tiling: &Tiling) {
        let _ = write!(
            self.out,
            " tile {} spacing {} repeat {} {}",
            format::rect(tiling.tile),
            numbers([tiling.spacing.0, tiling.spacing.1]),
            tiling.repeat.0,
            tiling.repeat.1
        );
    }

    fn paint(&mut self, paint: &Paint) {
        match paint {
            Paint::Color(fill) => {
                let _ = write!(self.out, " {}", color(*fill));
            }
            Paint::Gradient(gradient) => self.gradient(gradient),
            Paint::Image { id, pixelated } => {
                self.out.push_str(" file ");
                match self.document.image(*id).map(|image| &image.source) {
                    Some(source) => {
                        quote(&mut self.out, &source.url);
                        if let ImageBase::Sheet(sheet) = &source.base {
                            self.out.push_str(" from ");
                            quote(&mut self.out, sheet);
                        }
                    }
                    None => self.out.push('?'),
                }
                if *pixelated {
                    self.out.push_str(" pixelated");
                }
            }
        }
    }

    fn gradient(&mut self, gradient: &Gradient) {
        let (kind, points) = match gradient.line {
            GradientLine::Linear { start, end } => ("linear", [start, end]),
            GradientLine::Radial { center, radii } => ("radial", [center, radii]),
        };
        let _ = write!(self.out, " {kind} {}", numbers(points.concat()));
        for stop in &gradient.stops {
            let _ = write!(self.out, " {} {}", number(stop.offset), color(stop.color));
        }
    }

    /// Writes the runs of `item`, which is the text of `inline`.
    fn runs(&mut self, item: &Item, inline: InlineKey, origin: (f32, f32)) {
        let document = self.document;
        let Some(layout) = document.inline(inline) else {
            return;
        };
        let snaps = document.display_list().snaps(item);
        let runs = self
            .text_runs
            .entry(inline.root)
            .or_insert_with(|| document.text_runs(inline.root, origin, snaps));
        for (index, run) in runs.of(inline).enumerate() {
            self.out.push_str(if index == 0 { " " } else { "; " });
            quote(&mut self.out, &layout.run_text(&run.glyph_run));
            write_run(&mut self.out, run);
        }
    }
}

/// Writes what follows the text of `run`.
fn write_run(out: &mut String, run: &PaintedRun) {
    let values = [
        run.origin.0,
        run.origin.1,
        run.glyph_run.advance() * run.scale,
        run.glyph_run.run().font_size() * run.scale,
    ];
    let _ = write!(out, " {} {}", numbers(values), color(run.color));
    if let Some(selected) = &run.selected {
        let edges = selected.spans.iter().flat_map(|&(start, end)| [start, end]);
        let _ = write!(
            out,
            " selected {} {}",
            color(selected.color),
            numbers(edges)
        );
    }
    for decoration in &run.decorations {
        let PaintedDecoration {
            line,
            color: stroke,
            rect,
        } = decoration;
        let line = match line {
            DecorationLine::Underline => "underline",
            DecorationLine::LineThrough => "line-through",
        };
        let place = numbers([rect.y, rect.height]);
        let _ = write!(out, " {line} {} {place}", color(*stroke));
    }
}
