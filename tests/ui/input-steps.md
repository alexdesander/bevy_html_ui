# Input steps

A `<name>.input` file beside a [UI test case](README.md) holds steps, one per line. The recorder plays them in Chromium, and the test plays them in this crate and compares what happened.

```text
# Select a word and replace it
click 20 12 2
type hello
key Enter
```

A line that starts with `#` is a comment. Positions are CSS pixels.

## Steps

### Pointer

| Step | Does |
| --- | --- |
| `move X Y` | Moves the pointer |
| `down X Y [button [count]]`, `up X Y [button]` | Presses, releases. The button is `left` (the default), `right` or `middle`. `count` is the place in a row of clicks. |
| `click X Y [count]` | Presses and releases the left button. A `count` of 2 is a double click. |
| `wheel X Y DX DY` | Turns the wheel |
| `leave` | Leaves the page |

### Keyboard and IME

| Step | Does |
| --- | --- |
| `key NAME`, `keydown NAME`, `keyup NAME` | A key, with `Ctrl+`, `Alt+` or `Shift+` in front if needed: `key Ctrl+Shift+ArrowLeft` |
| `type TEXT` | Types the rest of the line, one key press per character |
| `compose TEXT [START END]` | Sets the composition. The offsets of the cursor count Unicode characters. The default is the end. |
| `compose-cancel`, `commit TEXT` | Cancels the composition, commits it. `commit` without a composition types at the selection. |

Key names are `Tab`, `Enter`, `Space`, `Escape`, the four `Arrow…` keys, `PageUp`, `PageDown`, `Home`, `End`, `Backspace`, `Delete`, `Insert`, or one printable ASCII character. A key with `Ctrl` types no text and works as a command. A key with `Alt` alone types its text, as on Linux.

The clipboard is not recorded, because headless Chromium does not use the system's. Copy and paste have tests of their own.

### Script

These do what a script would do to the first element that matches the selector.

| Step | Script |
| --- | --- |
| `select SELECTOR START END` | `setSelectionRange` |
| `value SELECTOR TEXT` | `value = TEXT` |
| `check SELECTOR on\|off` | `checked = …` |
| `focus SELECTOR` | `focus()` |
| `scroll SELECTOR X Y` | `scrollTo`. `html` scrolls the viewport. |
| `remove SELECTOR` | `remove()` |
| `hide SELECTOR`, `show SELECTOR` | Sets `display: none` in the `style` attribute, takes it out |
| `class SELECTOR +name -name …` | Adds the names with `+`, then removes those with `-` |
| `style SELECTOR PROPERTY [VALUE]` | Sets a property in the `style` attribute, or removes it without a value |

In `value`, `class` and `style`, the selector has no spaces: write `#a>.b`.

### Time

`wait MS` moves the clock forward. Nothing else does: the recorder stops all animations and transitions at time 0 and moves them only in `wait` steps. So values, events and pictures belong to exact times.

## What is recorded

The recording has a block after the load, and one after each step.

```text
- click 10 20 1
  event pointerdown 0/1/0
  :hover 0 0/1 0/1/0
  :active
  :focus
  :focus-visible
  :focus-within
  activeElement 0/1
  offset viewport 0 40
  at 0/1/0 0/1 0
  point 5 60: 0/1 0
```

| Line | Holds |
| --- | --- |
| `event` | An event and its target, in the order they were sent. `mouse*` events and `beforeinput` are left out. |
| `:hover` and the other states | The elements that match, in tree order |
| `activeElement` | The focused element, or `none` |
| `offset` | The scroll offsets, the viewport first |
| `at` | The elements at the step's position, topmost first |
| `point` | The same for each point of the `.points` file |
| `\| <path> <property>: <value>` | The computed values for the `.props` file |

Elements are paths of child indices. Some events carry more:

- Animation events have the name, the elapsed seconds and the pseudo-element: `event animationend 0/1/0 fade 1 ::before`. The block of the load is taken two frames after it, so it can hold an `animationstart`.
- Composition events have their quoted `data`. In cases with IME steps, `input` events have `isComposing` and `data`.

A case with an `input`, `select` or `progress` also gets the states of controls, and one line per control with the parts that its kind has.

```text
  :checked 0/1/3
  :disabled
  control 0/1/1 selection 1 3 backward scrollLeft 0 value "abc"
  control 0/1/3 checked true indeterminate false value "on"
  control 0/1/5 selectedIndex 1 value "b"
```

`selection` appears only while the field has focus. `tests/ui_common` reads these blocks as `StepRecord`, `InputStep` and `ControlRecord`.

## How they are compared

- If the steps in a recording are not those of the `.input` file, the test fails. Record the case again.
- `show`, `class` and `style` use the methods of `Dom`, and `wait` uses `Document::set_clock`.
- Chromium sends the `transitionrun` and `transitionstart` events of one change in an arbitrary order. They are compared sorted by target and property.
- Chromium sends no `compositionend` for a click inside the composing field. The test expects the one that this crate sends.

`tools/ui-fixtures/cases/controls` holds a case that uses every control step. It tests the recorder itself:

```sh
cargo run --release --manifest-path tools/ui-fixtures/Cargo.toml -- check tools/ui-fixtures/cases
```
