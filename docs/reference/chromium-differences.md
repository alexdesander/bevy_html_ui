# Differences from Chromium

Layout, styles, hit testing and pictures are compared with recordings of Chromium. This page lists what is missing and what is known to differ. The recorded cases that differ are in [tests/ui/exceptions.txt](../../tests/ui/exceptions.txt).

## Not supported

| Missing | Instead |
| --- | --- |
| Grid | Rows of flex boxes |
| Text shadows | A second copy of the text behind it, positioned absolutely and moved by a `transform` |
| Tables, floats, `position: sticky`, list markers | |
| `aspect-ratio` | |
| Conic and repeating gradients, `background-attachment`, `background-clip: text` | |
| 3D transforms, and the properties `translate`, `rotate` and `scale` | `transform` |
| Scroll-driven animations, `@property` | |
| Right-to-left layout | |

## By design

- `overflow: hidden` clips and does not scroll, except in text fields.
- The viewport scrolls only if `html` or `body` asks for it. See [Scrolling](../guide/scrolling.md).
- `cursor: auto` is the arrow over text too.
- Form controls and scrollbars have a look of their own.
- Glides of smooth scrolling have their own curve and length.
- With `::-webkit-scrollbar` rules of different thickness for both bars, both take the vertical one's.
- A scroll container that is laid out again starts without its `auto` scrollbars, as a fresh layout does. At most four rounds settle them.

## Layout

- Flex layout comes from taffy, which differs in a few corners:
  - a flex container in a block narrower than its padding and border
  - a percentage row gap in a column of auto height
  - the rounding of shrunk items in 64ths of a pixel
  - an item that overflows a container with auto margins on the cross axis, which is centered
  - percentage padding of items in a shrink-to-fit container
  - percentage heights in an absolutely positioned box of auto height
- `li` is a `block`, not a `list-item`. The border of `hr` is solid, not inset.
- A failed `<img>`, or one without a source, shows no broken-image box and no `alt` text. If it lacks a width or height, Chromium lays it out as an empty element, so that a failed block is as wide as its container.
- A select without its default look stands 1 px higher in a line of text at some font sizes (seen at 12, 13, 18, 20, 24 and 30 px). It leaves 20 px for its arrow, where Chromium sometimes leaves 21.
- The `::checkmark` glyph comes from the loaded fonts. At 10 px it is about 2 px wider than Chromium's, and so is a list as wide as its options.

## Text

- Preserved spaces that start a wrapped `pre-wrap` line are part of their text's box for that line.
- A collapsible space before the end padding of an element stays at the end of the line.
- An empty inline element right at a line break goes to the next line.
- A line can break before a digit after a hyphen if an element's padded end lies between them.
- An absolutely positioned box after a space that ends a full line stays on that line.
- A box with `vertical-align: middle` is a whole number of pixels from the baseline.
- A line with an inline element at the `top` and a taller box at the `bottom`, both taller than the line, is taller than in Chromium.

## Painting

- **Inline elements:** within a paragraph, all backgrounds and borders are painted before all text, not line by line. A block that splits a fading inline element fades as a picture of its own. `elements_at` finds an inline element that a block splits only on its line boxes.
- **Borders:** where two sides of different colors meet, each pixel belongs to one of them, without smoothing. The background of a rounded box reaches under the smooth outer edge of the border. Chromium holds it back if the border is opaque.
- **Tiny boxes:** a box whose edges round to the same pixel is not painted. Chromium paints one pixel if the box is larger than 4/64 of a pixel.
- **Underlines** follow the position and thickness in the font, without gaps. Chromium's are a tenth of the font size thick, start half of that below the baseline, and leave gaps around descenders.
- **Images:** shrunk or fractional tiles of a border image are smoothed once, where Chromium smooths twice. A fractional image that repeats along one axis is smoothed along the other axis in Chromium only. Fractional tiles or boxes of an image file can differ in a pixel at the edge.
- **Rasterizing:** the recordings come from Chromium's software renderer. It mixes enlarged images in 16 steps and covers curved edges by up to 0.41 more or less than their area. This crate mixes evenly and stays within 8/255.
- **Shadows** of turned and skewed boxes have smooth edges here, and the blur is skewed with the box.
- **Hit testing:** a box with round corners that clips one axis is hit where it is painted. Chromium tests its round padding box.
- The highlighted option of an open select has no focus ring.

## Computed values and parsing

- The side margins of `hr` read `auto`, where Chromium gives the used value.
- `border-*-width: inherit` gives 0 if the parent has no border style on that side. Chromium gives the declared width.
- The `transform` of an element that is not displayed is a matrix, where Chromium gives `none`.
- Positions of a gradient in `vw` and `vh` read in px, and its lengths are clamped as other lengths are.
- `:nth-child()` with numbers beyond ±2³⁰ follows the standard. Chromium never matches them.
- `@import` counts only before all other rules. Chromium also accepts one after a rule it dropped.
- `calc()` in a media feature is unknown, so its part of the query is false.
