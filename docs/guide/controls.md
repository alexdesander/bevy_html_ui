# Form controls

Buttons, text fields, checkboxes, radios, ranges, selects and progress bars work as in a browser.

```html
<label>Name <input type="text" maxlength="16" placeholder="Captain"></label>
<label><input type="checkbox" checked> Night sailing</label>
<label>Volume <input type="range" min="0" max="100" step="5" value="80"></label>
<select><option>Titan</option><option selected>Europa</option></select>
<progress value="0.4"></progress>
<button disabled>Set sail</button>
```

| Element | Kinds |
| --- | --- |
| `input` | `type` is `text` (the default), `password`, `checkbox`, `radio` or `range`. Others are errors. |
| `textarea`, `select` with `option`, `progress`, `button` | One each. A `select` takes a single choice. |
| `label` | Belongs to the control inside it, or to the one named by `for` |

The easiest way to connect a control to the game is a [two-way binding](bindings.md#two-way-bindings).

## From Rust

Read and set a control with the methods of `Dom`.

| Read | Set | For |
| --- | --- | --- |
| `value` | `set_value` | Every control with a value |
| `checked` | `set_checked` | Checkboxes and radios. Checking a radio unchecks its group. |
| `indeterminate` | `set_indeterminate` | Checkboxes. Reading works for radios and `progress` too. |
| `selected_index` | `set_selected_index` | Selects |
| `selection_range` | `Document::set_selection_range` | The selection of a text field, in UTF-16 code units |

Changes from Rust send no event. A range clamps to `min` and `max` and snaps to `step`.

## Events

- `input` is sent for each edit, and `change` when the edit is committed: on losing focus, on Enter in a single-line field, or on releasing a range.
- Both work as [actions](input.md#actions) too: `<input data-on-change="rename(value)">`.

## Editing text

| Keys or pointer | Does |
| --- | --- |
| Enter | Commits a single-line field, inserts a line break in a textarea |
| Shift with the arrows, Home or End | Extends the selection |
| Double click, triple click | Selects a word, a paragraph |
| Dragging past the edge | Scrolls the field |
| Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V | Select all, copy, cut, paste. A password field does not copy or cut. |
| Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y | Undo, redo |

Undo after a canceled composition, and word boundaries between Latin and Han letters, can differ from Chromium.

## Styling

The controls have a look of their own on top of Chromium's box model. Change it as you would in a browser:

- `accent-color` and `caret-color` tint the default look.
- `appearance: none` removes it. Then style the parts of a range with `::-webkit-slider-runnable-track` and `::-webkit-slider-thumb`, and those of a progress bar with `::-webkit-progress-bar` and `::-webkit-progress-value`.
- `appearance: base-select` makes a select and its list stylable, with `::picker(select)`, `::picker-icon` and `::checkmark`.
- `::selection` colors the selected text of a focused field.
- `:checked`, `:disabled`, `:placeholder-shown`, `:open` and the other states are in the [selector reference](../reference/selectors.md).
