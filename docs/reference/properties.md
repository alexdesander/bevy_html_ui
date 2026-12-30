# CSS properties

Declarations that the parser does not understand are dropped with a message in the log, and the ones around them are kept. If CSS has the feature but this crate does not, such as `display: grid`, the message says so.

## Values

| Kind | Supported |
| --- | --- |
| Lengths | `px`, `em`, `rem`, `vw`, `vh`, `vmin`, `vmax`, and percentages where the property has them |
| `calc()` | `+`, `-`, `*`, `/`, parentheses and mixed units |
| Colors | Names, `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, `hsl()`, `hsla()` with commas or spaces, `transparent`, `currentcolor` |
| Every property | `inherit`, `initial`, `unset`, `!important` |
| Custom properties | `--name: value` and `var(--name, fallback)` |
| Images | `url(file.png)`, `url(texture:name)`, `linear-gradient()`, `radial-gradient()` |

## Shorthands

A shorthand sets all its longhands. The parts you leave out get their initial values.

| Shorthand | Sets |
| --- | --- |
| `margin`, `padding`, `inset` | The four sides, from one to four values |
| `border` | Width, style and color of all four sides; it resets `border-image` |
| `border-top`, `border-right`, `border-bottom`, `border-left` | Width, style and color of one side |
| `border-width`, `border-style`, `border-color` | The four sides, from one to four values |
| `border-radius` | The four corners, with `/` before vertical radii |
| `border-image` | An image, a slice with `/` before a width and another before an outset, and a repetition |
| `flex` | `flex-grow`, `flex-shrink`, `flex-basis` |
| `flex-flow` | `flex-direction`, `flex-wrap` |
| `gap` | `row-gap`, `column-gap` |
| `font` | `font-style`, `font-weight`, `font-stretch`, `font-size`, `line-height`, `font-family` |
| `overflow` | `overflow-x`, `overflow-y` |
| `text-decoration` | `text-decoration-line` only |
| `background-position` | `background-position-x`, `background-position-y`: a list of positions of one to four parts |
| `background` | A list of layers of an image, a position and size, a repetition, an origin and a clip, with a color in the last one; not `background-attachment` |
| `transition` | A list of transitions, each a property, a duration, an easing function, a delay and a behavior in any order |
| `animation` | A list of animations, each a name, a duration, an easing function, a delay, an iteration count, a direction, a fill mode and a play state in any order |

## Box and size

| Property | Values | Inherited |
| --- | --- | --- |
| `display` | `block`, `inline`, `inline-block`, `flex`, `inline-flex`, `none` | no |
| `box-sizing` | `content-box`, `border-box` | no |
| `width`, `height`, `min-width`, `min-height` | `auto`, a length or percentage | no |
| `max-width`, `max-height` | `none`, a length or percentage | no |
| `margin-top`, `margin-right`, `margin-bottom`, `margin-left` | `auto`, a length or percentage, negative too | no |
| `padding-top`, `padding-right`, `padding-bottom`, `padding-left` | A length or percentage | no |
| `visibility` | `visible`, `hidden`, `collapse` | yes |
| `content` | `normal`, `none`, or strings, which are joined: the text of a pseudo-element | no |

`content` applies to `::before` and `::after`.

## Position

| Property | Values | Inherited |
| --- | --- | --- |
| `position` | `static`, `relative`, `absolute`, `fixed` | no |
| `top`, `right`, `bottom`, `left` | `auto`, a length or percentage | no |
| `z-index` | `auto`, an integer | no |

## Flexbox

| Property | Values | Inherited |
| --- | --- | --- |
| `flex-direction` | `row`, `row-reverse`, `column`, `column-reverse` | no |
| `flex-wrap` | `nowrap`, `wrap`, `wrap-reverse` | no |
| `flex-grow`, `flex-shrink` | A number, not negative | no |
| `flex-basis` | `auto`, a length or percentage | no |
| `justify-content`, `align-content` | `normal`, `start`, `end`, `flex-start`, `flex-end`, `flow-start`, `flow-end`, `center`, `stretch`, `space-between`, `space-around`, `space-evenly` | no |
| `align-items` | `normal`, `stretch`, `start`, `end`, `flex-start`, `flex-end`, `flow-start`, `flow-end`, `center`, `baseline` | no |
| `align-self` | `auto`, `normal`, `stretch`, `start`, `end`, `flex-start`, `flex-end`, `flow-start`, `flow-end`, `center`, `baseline` | no |
| `row-gap`, `column-gap` | `normal`, a length or percentage | no |
| `order` | An integer | no |

`flow-start` and `flow-end` are Chromium's computed names of `flex-start` and `flex-end`. They mean the same.

## Backgrounds

| Property | Values | Inherited |
| --- | --- | --- |
| `background-color` | A color | no |
| `background-image` | A list of layers, the topmost first: `none`, an image file or game texture, a linear or a radial gradient | no |
| `background-position-x` | A list of `left`, `center`, `right`, a length or percentage; one from the left or right | no |
| `background-position-y` | A list of `top`, `center`, `bottom`, a length or percentage; one from the top or bottom | no |
| `background-size` | A list of `cover`, `contain`, `auto`, one or two lengths or percentages | no |
| `background-repeat` | A list of `repeat`, `no-repeat`, `space`, `round`, one or two, or `repeat-x`, `repeat-y` | no |
| `background-origin`, `background-clip` | A list of `border-box`, `padding-box`, `content-box` | no |

**Gradients** take one or more colors with no, one or two positions, and color hints. `linear-gradient()` takes an angle, or `to` with a side or a corner. `radial-gradient()` takes every shape, size and center of CSS Images 3. Colors are mixed as premultiplied sRGB, as browsers do by default. Other color spaces (`in oklab`) are not supported.

A gradient needs no texture. A tile that repeats costs as much as one tile.

## Borders and shadows

| Property | Values | Inherited |
| --- | --- | --- |
| `border-top-width`, `border-right-width`, `border-bottom-width`, `border-left-width` | `thin`, `medium`, `thick`, a length | no |
| `border-top-style`, `border-right-style`, `border-bottom-style`, `border-left-style` | `none`, `solid` | no |
| `border-top-color`, `border-right-color`, `border-bottom-color`, `border-left-color` | A color | no |
| `border-top-left-radius`, `border-top-right-radius`, `border-bottom-right-radius`, `border-bottom-left-radius` | One or two lengths or percentages: horizontal, then vertical radius | no |
| `border-image-source` | `none`, an image file or game texture, a linear or a radial gradient | no |
| `border-image-slice` | One to four numbers or percentages, and whether to fill the middle | no |
| `border-image-width` | One to four of `auto`, a number, a length or percentage | no |
| `border-image-outset` | One to four numbers or lengths | no |
| `border-image-repeat` | One or two of `stretch`, `repeat`, `round`, `space` | no |
| `box-shadow` | `none`, or a list of shadows, the topmost first: an offset, a blur and a spread, a color and whether it is inset | no |

**Border images** draw nine areas of an image in place of the border: the corners, the sides, and the middle if `fill` is set. Until the image has loaded, or if it failed, the normal border shows. As in Chromium:

- Slices given as numbers are CSS pixels of a gradient and pixels of an image file.
- Widths are whole pixels of the document.
- If a percentage cuts through a pixel of a file, the tiles show all of that pixel.

**Shadows** take no room in the layout. An outer shadow never shows through a translucent box.

## Images

| Property | Values | Inherited |
| --- | --- | --- |
| `image-rendering` | `auto`, `pixelated`, `crisp-edges` | yes |
| `object-fit` | `fill`, `contain`, `cover`, `none`, `scale-down` | no |
| `object-position` | One, two or four parts: `left`, `center`, `right`, `top`, `bottom`, a length or percentage, from a side with four | no |

`pixelated` and `crisp-edges` both keep hard pixel edges. See [Images](../guide/images.md) for files and textures.

## Text and fonts

| Property | Values | Inherited |
| --- | --- | --- |
| `color` | A color | yes |
| `font-family` | Family names and generic families, in order of preference | yes |
| `font-size` | `xx-small` to `xxx-large`, `larger`, `smaller`, a length or percentage | yes |
| `font-weight` | `normal`, `bold`, `bolder`, `lighter`, a number from 1 to 1000 | yes |
| `font-style` | `normal`, `italic`, `oblique` | yes |
| `font-stretch` | `normal`, `ultra-condensed` to `ultra-expanded`, a percentage | yes |
| `line-height` | `normal`, a number, a length or percentage | yes |
| `letter-spacing`, `word-spacing` | `normal`, a length | yes |
| `text-align` | `start`, `end`, `left`, `right`, `center`, `justify` | yes |
| `text-decoration-line` | `none`, or `underline` and `line-through`, one or both | no |
| `white-space` | `normal`, `nowrap`, `pre`, `pre-wrap`, `pre-line` | yes |
| `vertical-align` | `baseline`, `top`, `middle`, `bottom` | no |

## Scrolling

| Property | Values | Inherited |
| --- | --- | --- |
| `overflow-x`, `overflow-y` | `visible`, `hidden`, `clip`, `auto`, `scroll` | no |
| `scrollbar-width` | `auto`, `thin`, `none` | no |
| `scroll-behavior` | `auto`, `smooth` | no |

See [Scrolling](../guide/scrolling.md) for what each value does. If both axes clip, the content is cut at the round inner edge of the border.

## Pointer and controls

| Property | Values | Inherited |
| --- | --- | --- |
| `cursor` | `auto`, `default`, `none`, `context-menu`, `help`, `pointer`, `progress`, `wait`, `cell`, `crosshair`, `text`, `vertical-text`, `alias`, `copy`, `move`, `no-drop`, `not-allowed`, `grab`, `grabbing`, `e-resize`, `n-resize`, `ne-resize`, `nw-resize`, `s-resize`, `se-resize`, `sw-resize`, `w-resize`, `ew-resize`, `ns-resize`, `nesw-resize`, `nwse-resize`, `col-resize`, `row-resize`, `all-scroll`, `zoom-in`, `zoom-out` | yes |
| `pointer-events` | `auto`, `none` | yes |
| `appearance` | `none`, `auto`, `base-select`, and `button`, `checkbox`, `listbox`, `menulist`, `menulist-button`, `meter`, `progress-bar`, `radio`, `searchfield`, `textarea`, `textfield`, which behave as `auto` | no |
| `accent-color` | `auto` or a color | yes |
| `caret-color` | `auto` or a color | yes |

- `cursor: auto` is the arrow everywhere, also over text. Images are not supported. The `-webkit-` names of `grab`, `grabbing`, `zoom-in` and `zoom-out` are accepted.
- `pointer-events: none` hides an element from the pointer. A descendant can turn it on again.
- Changing `cursor` or `pointer-events` causes no layout and no painting.

## Transform and opacity

| Property | Values | Inherited |
| --- | --- | --- |
| `transform` | `none`, or any number of `translate(10px, 50%)`, `translateX(10px)`, `translateY(50%)`, `scale(2)`, `scaleX(2)`, `scaleY(50%)`, `rotate(45deg)`, `skew(5deg, 5deg)`, `skewX(5deg)`, `skewY(5deg)`, `matrix(1, 0, 0, 1, 0, 0)` | no |
| `transform-origin` | One or two parts: `left`, `center`, `right`, `top`, `bottom`, a length or percentage | no |
| `opacity` | A number or a percentage, from 0 to 1 | no |

## Transitions and animations

| Property | Values | Inherited |
| --- | --- | --- |
| `transition-property` | `all`, `none`, or a list of property names | no |
| `transition-duration` | A list of times in seconds or milliseconds, not negative | no |
| `transition-delay`, `animation-delay` | A list of times in seconds or milliseconds | no |
| `transition-timing-function`, `animation-timing-function` | A list of easing functions: `linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`, `step-start`, `step-end`, `cubic-bezier(0.25, 0.1, 0.25, 1)`, `steps(4, jump-end)`, `linear(0, 0.5 25%, 1)` | no |
| `transition-behavior` | A list of `normal`, `allow-discrete` | no |
| `animation-name` | A list of `none` and the names of keyframes rules, identifiers or strings | no |
| `animation-duration` | A list of `auto` and times in seconds or milliseconds, not negative | no |
| `animation-iteration-count` | A list of `infinite` and numbers, not negative | no |
| `animation-direction` | A list of `normal`, `reverse`, `alternate`, `alternate-reverse` | no |
| `animation-fill-mode` | A list of `none`, `forwards`, `backwards`, `both` | no |
| `animation-play-state` | A list of `running`, `paused` | no |

Each of these takes a list. There is one transition per entry of `transition-property` and one animation per entry of `animation-name`. The other lists repeat to that length.

- In the shorthands, the first time is the duration and the second the delay. In `transition`, a negative first time is the delay.
- In the shorthands, a keyword is first taken as an easing function or another keyword, and only then as a name. So `animation: ease ease` runs the keyframes named `ease`.
- A name in `transition-property` that is unknown or not supported is kept and does nothing.
- `cubic-bezier()` takes x from 0 to 1 and any y.
- `steps()` takes at least 1 step (2 with `jump-none`) and `jump-start`, `jump-end`, `jump-none`, `jump-both`, `start` or `end`.
- `linear()` takes at least two points, each a number with up to two percentages. Missing percentages are filled in evenly.
- `calc()` on times is not supported.

Computed values read as in Chromium: `250ms` is `0.25s`, and `step-end` is `steps(1)`.
