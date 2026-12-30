# Elements and the HTML parser

## Elements

| Element | Shown as |
| --- | --- |
| `html`, `body`, `div`, `p`, `h1`, `h2`, `h3`, `h4`, `h5`, `h6`, `ul`, `ol`, `li`, `hr`, `section`, `header`, `footer`, `nav`, `main`, `article`, `aside` | A block |
| `span`, `a`, `strong`, `em`, `b`, `i`, `u`, `s`, `small`, `label` | Inline |
| `button`, `input`, `textarea`, `select`, `progress` | A [form control](../guide/controls.md), as an inline block |
| `option` | A choice in the list of a `select`. Elsewhere it is a block. |
| `br` | A line break |
| `img` | An [image](../guide/images.md), inline |
| `head`, `title`, `link`, `style`, `meta` | Nothing |

Default styles are those of Chromium: margins and sizes of headings, paragraphs, lists and `body`, bold `b` and `strong`, italic `i` and `em`, underlined `u` and `a[href]`, struck `s`, smaller `small`. An `li` has no marker, and `hr` is a gray line.

- An element with the `hidden` attribute is not shown.
- An unknown element such as `<x-gauge>` is kept as an inline element.
- An element of HTML that is not in the table, such as `table` or `pre`, is an error. So is an `input` with another `type` than `text`, `password`, `checkbox`, `radio` or `range`. A missing or empty `type` means `text`.

## The parser is strict

A browser repairs broken markup silently. This parser reports it, so that you find mistakes early. These are errors:

- a missing `<!DOCTYPE html>`, `html`, `head` or `body`
- a missing or wrong end tag, or `<div/>` for an element that needs an end tag
- the same attribute twice
- content after `</html>`, and text directly in `html` or `head`
- an unknown named character reference such as `&foo;`
- a block in a `p`, a heading directly in a heading, and an `a`, `button`, `li` or `option` in another one
- anything but `option`s and white space in a `select`

## Details

- Comments, numeric and common named character references, and all ways to quote attributes work.
- White space is kept as in Chromium.
- `<script>` is skipped with a warning.
- `<style>` applies if its `type` is missing, empty or `text/css`. `<link>` applies if its `rel` contains `stylesheet` and not `alternate`. Both take a `media` attribute.
