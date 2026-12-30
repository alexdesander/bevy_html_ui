# Limits

Documents and stylesheets are treated as untrusted input: nothing panics, whatever they contain, and the constants in `bevy_html_ui::limits` bound the work and the memory.

Past a limit, the document is refused or the excess is dropped, with a message. Only a selector match that runs out of steps fails silently.

## Documents

| Limit | Value |
| --- | --- |
| `MAX_INPUT_BYTES`, `MAX_CSS_BYTES`: an HTML file; a stylesheet or `style` attribute | 4 MiB each |
| `MAX_NODES`: nodes in a document | 65,536 |
| `MAX_DEPTH`: how deep a node sits, `<html>` at 1 | 256 |
| `MAX_BOX_DEPTH`: how deep an element sits and still gets a box, an `inline-block` or `inline-flex` around it counting twice | 64 |
| `MAX_ATTRIBUTES`: attributes of one element | 64 |
| `MAX_DIAGNOSTICS`: diagnostics kept from one parse or update | 1,024 |
| `MAX_IMAGES`: image files and game textures a document uses, each URL and sheet counting once | 4,096 |
| `MAX_PANEL_SIZE`: texels along either side of a world panel, also bounded by the device | 8,192 |

## Stylesheets

| Limit | Value |
| --- | --- |
| `MAX_STYLESHEETS`: sheets in a cascade, imports included | 256 |
| `MAX_RULES`: rules in one sheet | 65,536 |
| `MAX_RULE_NESTING`: `@media` and `@starting-style` blocks inside each other | 16 |
| `MAX_DECLARATIONS`: longhand declarations in one block | 4,096 |
| `MAX_CSS_NESTING`: blocks and functions inside each other | 32 |
| `MAX_CALC_DEPTH`: `calc()` and parentheses inside a `calc()` | 16 |
| `MAX_SELECTOR_COMBINATORS`: combinators in one selector | 64 |
| `MAX_BACKGROUND_LAYERS`: layers in one list | 64 |
| `MAX_SHADOWS`: shadows in one `box-shadow` | 64 |
| `MAX_COLOR_STOPS`: colors and hints in one gradient, a color with two positions counting twice | 256 |
| `MAX_TRANSFORM_FUNCTIONS`: functions in one `transform` | 64 |

## Animations

| Limit | Value |
| --- | --- |
| `MAX_MOTION_LIST`: entries in one list of a `transition-*` or `animation-*` property | 64 |
| `MAX_EASING_STEPS`: steps of one `steps()` | 65,536 |
| `MAX_LINEAR_STOPS`: points of one `linear()`, a number with two positions counting twice | 256 |
| `MAX_KEYFRAMES`: keyframes in one `@keyframes`, each offset counting once | 256 |
| `MAX_KEYFRAMES_RULES`: `@keyframes` rules in a document's cascade | 1,024 |
| `MAX_ANIMATIONS`: animations and transitions a document runs at once | 4,096 |

## Work of one update

| Limit | Value |
| --- | --- |
| `MAX_MATCH_STEPS`: steps of one selector match | 1,048,576 |
| `MAX_STYLE_STEPS`: steps of one styling pass | 33,554,432 |
| `MAX_SUBSTITUTION_BYTES`: what `var()` produces for one property | 64 KiB |
| `MAX_GENERATED_TEXT`: text of the pseudo-elements of one document | 4 MiB |
| `MAX_INLINE_SPANS`: styled spans in one paragraph | 16,384 |
| `MAX_LAYOUT_STEPS`: boxes computed in one layout | 4,194,304 |
| `MAX_PAINT_ITEMS`: items in one display list, a gradient counting once more per color | 262,144 |
| `MAX_GROUPS`: elements of one document that fade as pictures | 256 |
| `MAX_GROUP_DEPTH`: such elements inside each other | 8 |
| `MAX_MATCHED_RULES`: rules returned per inspection across all sheets | 1,024 |

An update counts only the work it does. So an incremental update can succeed where building the same document from scratch would run out of steps.

Beyond `MAX_GROUPS` or `MAX_GROUP_DEPTH`, overlapping content fades item by item and can look darker where it overlaps.

## Bindings

| Limit | Value |
| --- | --- |
| `MAX_EXPRESSION_BYTES`: one binding expression | 4,096 |
| `MAX_EXPRESSION_DEPTH`: operators, formatters, path steps and parentheses inside each other in one expression | 64 |
| `MAX_FORMATTER_ARGUMENTS`: arguments of one formatter | 8 |
| `MAX_BOUND_TEXT_BYTES`: the text one binding gives | 64 KiB |
| `MAX_BINDINGS`: bindings in one document | 16,384 |
| `MAX_SOURCES`: source names the bindings of one document read | 256 |
| `MAX_LOOP_COPIES`: copies one `data-for` makes | 4,096 |
| `MAX_LOOP_ENTRIES`: loop entries one document holds, those `data-if` filters out included | 65,536 |
| `MAX_SNAPSHOT_BYTES`: estimated bytes of the copies of list entries one document keeps | 16 MiB |
| `MAX_SNAPSHOT_VALUES`: reflected values in one list entry that is copied | 256 |

- An expression past its limits does not parse. A text that is too long fails to evaluate.
- Copies made by a loop count toward `MAX_NODES`. The first copy that would pass it is left out, with all after it.
- Loop entries count in document order, whether or not `data-if` keeps their copies. An outer loop's entries count before those of the loops inside it.

**Snapshots.** To see which list entries changed, a document keeps copies of them. Only entries made of numbers, booleans, characters, strings, and structs, tuples, enums, lists, arrays and maps of these are copied. An entry of another type, a larger one, or one past `MAX_SNAPSHOT_BYTES` has no copy. It counts as changed whenever a source of its list changes.

## Input

| Limit | Value |
| --- | --- |
| `MAX_INPUT_EVENTS`: events one input dispatches | 1,040 |
| `MAX_QUEUED_EVENTS`: events, and actions, a document keeps until they are taken | 16,384 |
| `MAX_ACTION_ARGUMENTS`: arguments of one markup action | 16 |
| `MAX_FIELD_VALUE`: bytes of a text field's value that typing and pasting reach | 64 KiB |
| `MAX_UNDO_STEPS`: undo steps a text field keeps | 100 |
| `MAX_CLIPBOARD_TEXT`: bytes of clipboard text one paste takes in | 64 KiB |
