# Architecture

## From files to pixels

```text
HTML ─── html ──▶ Dom ────────┐
                              ├── style ──▶ styles ── layout ──▶ boxes ── paint ──▶ display list ── render ──▶ pixels
CSS ──── css ───▶ stylesheets ┘
```

- A `Document` (`src/document`) owns everything from the `Dom` to the display list, and runs the steps between them.
- The game changes the `Dom`, or binds its data to it (`src/bind`).
- An input changes the `Dom` too, and sends events and actions (`src/interact`).
- The plugin (`src/plugin`) puts documents into a Bevy app: it loads files, hands over input and time, and draws.

Everything except `render` and `plugin` works without Bevy's renderer and without a GPU. This *core* is what remains with `--no-default-features`.

## Modules

Each folder in `src` has a `mod.rs` that says what its files are for. Start there.

| Module | What it does |
| --- | --- |
| **Reading** | |
| `html` | Parses HTML strictly. What a browser would repair is an error. |
| `css` | Parses stylesheets, selectors and values |
| `diagnostic` | A problem in a file, with its line and column |
| **The document** | |
| `dom` | The tree of elements and texts |
| `controls` | The values and states of form controls |
| `document` | Keeps a document up to date, and answers questions about it |
| `bind` | Expressions, and the attributes that bind data |
| `interact` | What the pointer, keys, navigation and text input do |
| `translation` | Where the texts of `t()` come from, and messages in Fluent files |
| `fluent_bundle` | A [modified copy](../src/fluent_bundle/PATCH.md) of fluent-bundle, for the feature `fluent` |
| **The steps of an update** | |
| `style` | The cascade, animations, and what a change affects |
| `layout` | Boxes, sizes and text. Uses taffy and parley. |
| `paint` | The display list |
| **Bevy** | |
| `render` | Draws display lists with wgpu |
| `plugin` | The systems and components of the app |
| **Everywhere** | |
| `limits` | Every bound on untrusted documents |
| `image` | The image files that a document names, and their states |
| `revision` | Numbers that tell whether something changed |
| **For development** | |
| `dump` | Prints a document as text |
| `benchmarks`, `docs_tests`, `test_support` | Speed limits, checks of this documentation, and shared test code |

The tests and tools outside of `src` are listed in [Contributing](../CONTRIBUTING.md#tests).

## Where to make a change

All paths are in `src`.

| To | Start at | Then |
| --- | --- | --- |
| Support a CSS property | The table in `css/properties/mod.rs` | Its parser in `css/properties/parse`, its field in `style/computed`, and `layout` or `paint`, which read it |
| Animate a type of value | `style/animate/interpolate/values.rs` | |
| Support a pseudo-class | `css/selector/parse/pseudo.rs` | `css/selector/matching.rs`, and `dependencies.rs` beside it for what it depends on |
| Accept an HTML element | `html/vocabulary.rs` | `controls`, if it has a value |
| Change what a key or the pointer does | `interact/keyboard.rs`, `interact/pointer.rs` | `interact/field` for text fields |
| Add a formatter for bindings | `bind/formatters.rs` | |
| Change how something looks | `paint` | `render/encode`, and the shaders in `render/shaders` |
| Change when a system runs | The tables in `plugin/mod.rs` and `plugin/render_app/mod.rs` | |
| Raise a limit | `limits.rs` | |

Update the [reference](reference/properties.md) with the code. `docs_tests` fails if its tables and the code differ.

## What is kept between frames

A document is computed in steps, and each step keeps its result until the next frame. `Document::update_bindings` runs the first step, and `Document::update` runs the others.

| Step | Turns | Into | Code |
| --- | --- | --- | --- |
| Bindings | The data of the game | Texts and attributes in the tree | `src/bind` |
| Styles | The tree and the stylesheets | One computed style per element | `src/style` |
| Boxes | The computed styles | A tree of boxes | `src/layout` |
| Layout | The boxes and the fonts | Sizes, places and shaped text | `src/layout` |
| Paint | The laid out boxes | The display list, which the renderer draws | `src/paint` |

A change starts at the first step that it affects, and only the affected parts run again. `src/document` decides which parts these are.

| Example | Bindings | Styles | Boxes | Layout | Paint |
| --- | --- | --- | --- | --- | --- |
| A bound number shows another text | That binding | | | Its paragraph, and the ancestors if its size changed | Its paragraph |
| A hovered button gets another color | | The button and its children | | | The changed boxes |
| `display: none` hides a panel | | The panel | Its parent is filled again | From the parent up to the root | Everything |
| A list scrolls | | | | | Nothing, only a transform changes |
| An animation frame of `transform` or `opacity` | | Only that element's animation | | | Nothing, only a transform or an opacity changes |

If nothing changed, no step does anything.

**The rule behind it:** after an update, the document is the same as a new one with the same tree, stylesheets, viewport and fonts. Random tests in `src/document/update_tests` compare the two. There is one exception: an `<img>` whose `src` changed keeps showing its old image until the new one has loaded or failed.

### Bindings

| Kept | Stale when | Then |
| --- | --- | --- |
| The compiled expressions, from the first `update_bindings` | Never. Moving or removing a node ends its bindings. | |
| The last value of each binding | A source that it reads has a new revision | The binding is evaluated. An equal value changes nothing. |
| The copies that `data-if` and `data-for` made, and a snapshot of each small list entry | The list or the condition is evaluated again | Only copies whose entry changed are evaluated |

### Styles

| Kept | Stale when | Then |
| --- | --- | --- |
| The index of all rules, and what their selectors depend on | New stylesheets are set | It is built again, and every element is styled |
| Which `@media` conditions apply | The viewport changes | They are decided again. If one flips, every element is styled. |
| The parsed `style` attributes | The text of the attribute changes, or the element comes into the tree | The attribute is parsed |
| The computed styles, with custom properties and pseudo-elements | The tree marks the element or something that its selectors read | The element is styled, and its children if they inherit something new |
| The animations and their start times | Their element is styled | They are matched by name, so a running animation goes on |
| The list of used images and their states | A style names other files | It is listed again. An image keeps its id while something names it. |

All elements are styled again after

- new stylesheets,
- a new scale,
- a new viewport size, if a declaration has a viewport unit or an `@media` condition flips,
- a styling pass that ran out of steps, at the next change,
- more removed or moved nodes than the tree lists. Then all boxes are built again too.

At a new time, only the running animations are sampled, without matching any rule. An animated custom property is the exception. If nothing animates, a new time costs nothing.

### Boxes and layout

Each new style is compared with the old one. The result, a `Damage`, says whether the element needs other boxes, a new layout or only new paint.

| Kept | Stale when | Then |
| --- | --- | --- |
| The box tree | Children, `display` or `position` change, or a text appears or disappears | The box around the change is filled again. Unchanged boxes in it stay, with their layout. |
| The layout of each box | Its style, its content or the size of its image changes | The box and its ancestors are laid out. The others answer from their cache. |
| The shaped text of each block of text | Its text, its fonts or its text styles change | It is shaped again. A new width only breaks the lines again, and a new color only lists the pieces again. |
| Positions in the document | Something was laid out | They are computed again |
| Scroll offsets | The element no longer scrolls | They are dropped. After each layout, the others are clamped to their new range. |

A smooth scroll moves its offset a little in every update, by the real time.

Two shortcuts keep a changed text cheap. Its block is laid out alone first, and the ancestors follow only if they read something that changed. A flex item that keeps its size can be laid out without its container.

The box tree is built whole after a change at the root element, and when a layout runs out of steps. New fonts shape every text again. A new viewport size starts the layout at the root, where the caches answer for what stays the same.

### Paint

| Kept | Stale when | Then |
| --- | --- | --- |
| The display list, and what it was painted from | A box looks different or was laid out | The changed boxes are painted again, and their items are replaced in the list |
| The transforms and opacities in the list | An element scrolls or animates them | Only these tables change |
| The grid that finds what is under the pointer | Something was laid out or scrolled | It is built at the next hit test. New transforms alone keep it. |

The list is built whole if its order or its structure may be another one. That is the case if boxes come or go, or if `position`, `z-index`, `overflow` or `visibility` changes. It is also the case if a transform or an opacity starts or stops to matter, if an image comes, or if several kinds of change meet in one update.

The list has a revision, which moves only if the content differs. The renderer does nothing while it stays the same, and otherwise encodes only the replaced items if it can.
