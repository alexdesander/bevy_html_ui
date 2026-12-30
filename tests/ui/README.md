# UI test cases

Each case is an HTML file, together with a recording of what Chromium made of it. `cargo test` compares this crate with the recordings. It needs no browser.

```text
cases/<group>/<name>.html        the document
cases/<group>/<name>.expected    recorded: the tree, the box of each element, the line boxes of each text
cases/<group>/<name>.png         recorded, in picture groups: a screenshot
cases/<group>/<name>.props       optional: properties whose computed values are recorded
cases/<group>/<name>.selectors   optional: selectors whose matches are recorded
cases/<group>/<name>.points      optional: points whose elements are recorded
cases/<group>/<name>.input       optional: input steps whose events and states are recorded
images/                          image files that every case can name
exceptions.txt                   the known differences
exceptions-web.txt               wider bounds for pictures in a browser
```

The tests are in `tests/ui_fixtures/`. Pictures are tested in `src/render/gpu/tests/pictures.rs`, which needs a GPU and is skipped without one.

**Never edit a recording by hand.** Only the recorder writes them.

## Adding a case

1. Write `cases/<group>/<name>.html`.
   - It must be valid for this crate's strict parser. Cases for parse errors go into `html-errors`, which has no recordings.
   - It has no `<script>` and no attribute that starts with `on`.
   - Its text uses the font Ahem: `@font-face { font-family: Ahem; src: url(ahem.ttf); }`. The file is there when Chromium loads the case, and so are the files of `images/`, as if they lay next to the case. Do not name a case like an image.
   - Files that it links, such as a stylesheet, go next to it.
   - Groups are one level deep. A file directly in `cases/`, or a folder in a group, is an error.
2. Add the optional files you need. Each holds one item per line. See [below](#optional-files).
3. Record it. Chromium must be on the `PATH`, or pass `--chromium <path>`.

   ```sh
   cargo run --release --manifest-path tools/ui-fixtures/Cargo.toml -- record tests/ui/cases --only <name>
   ```

4. Run `cargo test --test ui_fixtures`.

`check` instead of `record` writes nothing and reports where the recordings differ from what Chromium does now.

A case that this crate's parser rejects is recorded with a warning, so that a failing test shows the reason. `--strict` refuses it. A case whose fonts have not loaded is not recorded. A recording, optional file or picture without its `.html` is an error.

## Optional files

### `.props`

CSS properties, such as `color` or `::before color`. The test compares the computed value on every element.

- Record only properties for which `getComputedStyle` gives the computed value. For `width`, `height`, margins, paddings and insets it gives the used value, so take those only if they are plain lengths. Between two transitioned lengths, it gives the width as laid out, in 1/64 px.
- Name image files plainly, without `./` or percent escapes.
- Set `font-family` on `html` before you record it. Otherwise it reads "Times New Roman".

### `.selectors`

Selectors. The recording has the elements that `querySelectorAll` returns, as paths of child indices such as `0/1/3`, or `! invalid` if Chromium rejects the selector. A selector that Chromium accepts and this crate does not needs an exception.

### `.points`

Points as `x y` in CSS pixels. The recording has the elements that `elementsFromPoint` returns, topmost first.

### `.input`

Steps such as `click 10 20` or `type hello`. After each, the events, states and values are recorded. [Input steps](input-steps.md) describes the format.

## Kinds of groups

A marker file in the directory of a group changes how its cases are recorded.

| Marker file | Effect |
| --- | --- |
| none | Boxes are recorded, in a viewport of 800 × 600 |
| `tree-only` | Boxes are not recorded. Its text may use the system's font. |
| `pictures` | A screenshot is recorded too |
| `scrollbars` | Recorded with scrollbars that take room |

### Pictures

The marker file `pictures` holds the viewport of its cases: `200x200`, or `200x200@2` with a scale. The groups are named `pictures-<what>`. Groups of transforms are `tree-only` as well, because Chromium's boxes include the transform and this crate's do not.

- Show boxes, and no text except Ahem's squares on whole pixels. Other glyphs are drawn differently.
- Make a case that changes visibly if something moves by one pixel.
- Use few rounded corners, because Chromium draws them coarsely. `radii-dense.html` has many and needs an exception.
- Enlarged images with strong contrast need an exception. See [Differences from Chromium](../../docs/reference/chromium-differences.md#painting).

A case passes if at most 0.5 % of its pixels differ, and none by more than 96. A pixel differs if a channel is off by more than 8 of 255. If the case fails, the test names the worst pixel and writes the expected picture, the actual one and the difference to `target/ui-pictures/`. It empties that directory first.

### Scrollbars

These groups, and all cases with an `.input` file, are recorded over the DevTools protocol with classic scrollbars of 15 px. The recorder checks that first.

| Group | Compared |
| --- | --- |
| `scroll`, `scrollbar-parts` | Boxes |
| `scroll-hit` | Points only, because its boxes are transformed |
| `viewport-bars` | Boxes and points |
| `pictures-scrollbars`, `pictures-viewport-bars` | Pictures, after `scroll`, `wheel` and `move` steps |
| `interact` | Events and states. Boxes only for `webkit-scrollbar-sizes` and `overflow-scroll-takes-layout-space`. |

The first four take `scroll` steps only.

## Exceptions

A case that cannot match gets a line in `exceptions.txt`. It covers exactly one difference.

```text
<kind> <case path> <element path> — <reason>
picture <case path> <max percent>/<max difference> — <reason>
```

The kind is `tree`, `selector`, `style`, `box` or `order`. For `order`, name the first element at which the two lists for a point differ. A picture gets its own bound, such as `0.7/115`.

A line that is no longer needed fails the tests. So the file always lists exactly the real differences.

`exceptions-web.txt` has bounds for pictures that differ more in the browser tests (`cargo run --release -p web-test`), at most twice the native bound.
