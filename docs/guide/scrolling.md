# Scrolling

Give an element `overflow: auto` or `overflow: scroll`, and its content scrolls with the wheel, a finger, the keys and the scrollbars.

```css
.log { height: 200px; overflow-y: auto; scroll-behavior: smooth }
```

| `overflow` | Behavior |
| --- | --- |
| `auto` | Scrolls, and takes room for a scrollbar only when the content overflows |
| `scroll` | Scrolls, and always keeps room for the scrollbar |
| `hidden` | Clips. Scrolls only in a text field, to show the caret. |
| `clip` | Clips |
| `visible` | Shows the overflow. If the other axis is `auto`, `scroll` or `hidden`, it acts as `auto`. |

The viewport itself scrolls only if `html` or `body` sets `auto` or `scroll`. Otherwise content beyond the window is clipped. The value of `body` counts only if that of `html` is `visible`.

## From Rust

Offsets are CSS pixels. They are clamped to the range and survive a new layout.

| Method of `Document` | Does |
| --- | --- |
| `scroll_offset(node)`, `scroll_range(node)` | How far it is scrolled, and how far it can be |
| `scroll_to(node, x, y)`, `scroll_by(node, dx, dy)` | Scrolls |
| `scroll_into_view(node)` | Scrolls every container around the node by as little as possible |
| `scroll_to_with`, `scroll_by_with`, `scroll_into_view_with` | The same with a `ScrollBehavior`: `Auto` follows the CSS, `Instant` jumps, `Smooth` glides |
| `scroller()` | The root element while the viewport scrolls. Use it to scroll the viewport. |

Each change sends a `scroll` event. Scrolling is cheap: it moves a transform and does not style, lay out or paint anything again.

## Smooth scrolling

A glide takes 150 ms for short distances and up to 300 ms for long ones, in real time. A new step continues from where the current glide ends.

User scrolls glide by default. Turn that off with `smooth_scrolling: false` on `HtmlUiPlugin`. Scrolls from Rust follow their `ScrollBehavior` either way. In the headless core it is off until you call `Document::set_smooth_scrolling(true)`.

## Scrollbars

`scrollbar-width` sets the thickness: `auto` is 15 px, `thin` is 10 px and `none` is 0.

For a look of your own, use the same pseudo-elements as in Chromium. They apply while `scrollbar-width` is `auto`.

```css
.log::-webkit-scrollbar { width: 8px }
.log::-webkit-scrollbar-track { background: #0003 }
.log::-webkit-scrollbar-thumb { background: #ffc680; border-radius: 4px }
.log::-webkit-scrollbar-thumb:hover { background: white }
```

| Part | Notes |
| --- | --- |
| `::-webkit-scrollbar` | `width` sizes the vertical bar and `height` the horizontal one, in whole pixels. `auto` is 15 px, and a percentage counts as 0. `display: none` hides both, and the content still scrolls. |
| `::-webkit-scrollbar-track`, `-thumb`, `-corner` | Take backgrounds, borders, radii and shadows |

A thumb is at least 17 px long, or its `min-height` (`min-width` for a horizontal bar) if that is larger. If the two bars have different thicknesses and both show, both use the vertical one's.

The scrollbars of the viewport take the style of `body`'s rules, or else of the root element's.

`scrollbar_at(x, y)` tells which part of which scrollbar is at a point. `scrollbar_part(node)` tells which part is hovered or pressed.
