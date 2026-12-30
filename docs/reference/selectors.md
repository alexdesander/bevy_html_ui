# Selectors and at-rules

## Selectors

| Selector | Matches |
| --- | --- |
| `div`, `*` | By type, any element |
| `#id`, `.class` | By id, by class |
| `[name]`, `[name=value]`, `[name~=value]`, `[name\|=value]`, `[name^=value]`, `[name$=value]`, `[name*=value]` | By attribute. Add ` i` before the `]` to ignore ASCII case. |
| `a b`, `a > b`, `a + b`, `a ~ b` | Descendant, child, next sibling, later sibling |
| `a, b` | Either |
| `:not()`, `:is()`, `:where()` | Lists of selectors. `:is()` and `:where()` skip what they cannot parse. |

A selector with a pseudo-class or pseudo-element that is not listed here drops its rule, with a message in the log. Namespaces are not supported. Specificity follows the standard.

### Structure

| Selector | Matches |
| --- | --- |
| `:root`, `:empty` | `<html>`, an element without children |
| `:first-child`, `:last-child`, `:only-child`, `:first-of-type`, `:last-of-type`, `:only-of-type` | By position among the siblings |
| `:nth-child()`, `:nth-last-child()`, `:nth-of-type()`, `:nth-last-of-type()` | `An+B`, `odd` or `even`, without `of` |

### States

| Selector | Matches |
| --- | --- |
| `:hover`, `:active` | Under the pointer, pressed |
| `:focus`, `:focus-visible`, `:focus-within` | Has focus, shows it, contains it |
| `:disabled`, `:enabled` | Form controls that are disabled, or could be and are not |
| `:checked` | A checked checkbox or radio, a selected option |
| `:indeterminate` | A checkbox with this flag, a radio while none of its group is checked, a `progress` without a `value` |
| `:placeholder-shown` | A text field that shows its placeholder |
| `:read-write`, `:read-only` | An editable text field, every other element |
| `:open` | A select with an open list |

### Pseudo-elements

A pseudo-element goes at the end of a selector. Those of controls and scrollbars can be followed by `:hover` and `:active`.

| Selector | Styles |
| --- | --- |
| `::before`, `::after` | A box before or after the content. One colon works too. |
| `::placeholder` | The placeholder of an empty text field |
| `::selection` | The selected text of a focused text field: `color` and `background-color` |
| `::-webkit-scrollbar`, `::-webkit-scrollbar-track`, `::-webkit-scrollbar-thumb`, `::-webkit-scrollbar-corner` | [Scrollbars](../guide/scrolling.md#scrollbars). `:hover` and `:active` are those of the part. |
| `::-webkit-slider-runnable-track`, `::-webkit-slider-thumb` | The parts of a range with `appearance: none`. `:hover` and `:active` are those of the part. |
| `::-webkit-progress-bar`, `::-webkit-progress-value` | The parts of a `progress` with `appearance: none`. `:hover` and `:active` are those of the element. |
| `::picker(select)`, `::picker-icon`, `::checkmark` | The list of an open select, the arrow of a select with `appearance: base-select`, and the mark of the chosen option. `:hover` and `:active` are those of the element. |

**`::before` and `::after`** exist if a rule gives them `content`, even an empty string.

- They inherit from the element and are laid out as its first or last child. They can be blocks, inline elements, inline blocks, flex items or absolutely positioned.
- They are not in the tree: `:empty` and `:nth-child()` do not count them, and a click on them hits the element.
- `img` and `br` have none.

## At-rules

| At-rule | Does |
| --- | --- |
| `@media` | Applies its rules if the query matches |
| `@import url("file.css") query;` | Loads another sheet, optionally with a query. Only before all other rules. |
| `@font-face` | Loads a font: `font-family`, and the first `url()` of `src` |
| `@keyframes name` | Defines an animation. The name is an identifier or a string. `@-webkit-keyframes` works too. |
| `@starting-style` | Gives an element that has just appeared the style its transitions start from |

Other at-rules, such as `@supports`, `@layer` and `@container`, are skipped with a message, and the rules after them are kept.

### `@media`

- **Types:** `all` and `screen` match. Others never do.
- **Features:** `width` and `height`, with `min-` and `max-` or as a range: `(400px <= width < 800px)`. An unknown feature makes its part of the query false.
- **Logic:** `and`, `or`, `not`, `only` and lists with commas.

### `@keyframes`

- Selectors are `from`, `to` and percentages, alone or in lists. An invalid one drops its keyframe with a message.
- Declarations with `!important`, and those of `transition` and `animation` properties, are ignored with a message. The exception is `animation-timing-function`, which sets the easing from this keyframe to the next.
- All other properties can be animated. Those without steps in between, such as `display`, switch as in Chromium.
- If several rules have the same name, the last one whose `@media` matches counts.

### `@starting-style`

It can stand at the top level, in `@media`, or inside a style rule. Inside a rule it holds declarations for that rule's selectors, and declarations that follow it in the rule win over it.
