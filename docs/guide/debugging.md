# Debugging

## In the running game

In a debug build, press **F12** and point at an element. The overlay shows its boxes and the rules that match it. While the overlay is on, **Shift+F12** logs the boxes of the whole document, and all computed styles and matching rules of the element.

- `debug_overlay` on `HtmlUiPlugin` turns the keys on or off. It is on in debug builds.
- `UiDebug.enabled` turns the overlay on from code, in any build.

Problems in HTML, CSS and bindings are logged with file, line and column.

## From Rust

Use these after an update. Pass `None` for the element itself, or a `PseudoElement` for one of its pseudo-elements.

| Method of `Document` | Gives |
| --- | --- |
| `box_model(node, pseudo)` | The content, padding, border and margin rectangles, one set per box. An inline element has one box per line. |
| `matched_rules(node, pseudo)` | The rules that match, strongest first, each with its selector, specificity, origin, location and declarations |
| `set_debug_highlight(Some((node, pseudo)))` | Paints the boxes above the document. `None` clears them. |

Rectangles are CSS pixels from the document's origin. `BoxModel::to_viewport` adds transforms and scrolling to a point. The matched rules start with the `style` attribute and leave out starting styles, animations and transitions.

The `dump` module prints a document as text, for tests and bug reports:

| Function | Prints |
| --- | --- |
| `dump::tree` | The elements and texts |
| `dump::boxes` | The boxes with their positions |
| `dump::controls` | The values and states of form controls |
| `dump::display_list` | What is painted, in order |
| `dump::styles` | Chosen properties of all elements |
| `dump::element_styles` | All computed properties of one element |
| `dump::matched_rules` | The rules that match one element. A sheet's number is its index in `set_sheets`, from 0. |
