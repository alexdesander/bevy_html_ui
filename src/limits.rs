//! Bounds on untrusted documents, which keep parsing and every later step
//! finite in time and memory.
//!
//! The step budgets ([`MAX_STYLE_STEPS`], [`MAX_LAYOUT_STEPS`]) count the
//! work one update does, and an incremental update does not redo what did
//! not change: it can succeed where a fresh build of the same document
//! would run out. An updated document equals a fresh build of it only for
//! documents within the limits.

/// The largest HTML source accepted, in bytes.
pub const MAX_INPUT_BYTES: usize = 4 << 20;

/// The deepest a node may sit in a document: the document node is at depth 0,
/// `<html>` at 1, `<body>` at 2.
pub const MAX_DEPTH: usize = 256;

/// The most nodes a [`Dom`](super::Dom) holds at once, the document node and
/// the nodes created but not in the tree included.
pub const MAX_NODES: usize = 1 << 16;

/// The most attributes one element has.
pub const MAX_ATTRIBUTES: usize = 64;

/// The most diagnostics one parse of a document, of a stylesheet or of a
/// `style` attribute, or one update of a document returns: the last one says
/// that further ones were left out.
pub const MAX_DIAGNOSTICS: usize = 1024;

/// The largest stylesheet or `style` attribute accepted, in bytes.
pub const MAX_CSS_BYTES: usize = 4 << 20;

/// The deepest that blocks and functions nest in CSS, such as parentheses
/// inside a value.
pub const MAX_CSS_NESTING: u8 = 32;

/// The deepest that `calc()` and parentheses nest inside a `calc()`, the
/// outer one at depth 1.
pub const MAX_CALC_DEPTH: usize = 16;

/// The most longhand declarations one declaration block holds, after
/// shorthands are expanded: the rest of the block is left out.
pub const MAX_DECLARATIONS: usize = 4096;

/// The most layers one list of background layers holds: a declaration with
/// more is left out.
pub const MAX_BACKGROUND_LAYERS: usize = 64;

/// The most shadows one `box-shadow` holds: a declaration with more is left
/// out.
pub const MAX_SHADOWS: usize = 64;

/// The most entries a gradient's list of colors holds, hints included and
/// a color with two positions counting twice: a declaration with more is
/// left out.
pub const MAX_COLOR_STOPS: usize = 256;

/// The most functions one `transform` holds: a declaration with more is left
/// out.
pub const MAX_TRANSFORM_FUNCTIONS: usize = 64;

/// The most entries one list of a `transition-*` or `animation-*` property
/// holds, also as the `transition` or `animation` shorthand writes it: a
/// declaration with more is left out.
pub const MAX_MOTION_LIST: usize = 64;

/// The most steps one `steps()` easing function takes: a declaration with
/// more is left out.
pub const MAX_EASING_STEPS: u32 = 1 << 16;

/// The most points one `linear()` easing function holds, a number with two
/// positions counting twice: a declaration with more is left out.
pub const MAX_LINEAR_STOPS: usize = 256;

/// The most keyframes one `@keyframes` rule holds, each offset of a
/// keyframe's selector counting once: the rest of the rule is left out.
pub const MAX_KEYFRAMES: usize = 256;

/// The most `@keyframes` rules a document's cascade holds: the ones after
/// them are left out.
pub const MAX_KEYFRAMES_RULES: usize = 1024;

/// The most animations and transitions a document runs at once, each entry
/// of an element's `animation-name` that names a `@keyframes` and each
/// running transition counting once: the ones past it do not start, with
/// one diagnostic.
pub const MAX_ANIMATIONS: usize = 4096;

/// The most images a document uses, each URL and what it is relative to
/// counting once: the ones that come after them in the order of the tree
/// paint nothing.
pub const MAX_IMAGES: usize = 4096;

/// The most texels along either side of a world panel, also bounded by the GPU.
pub const MAX_PANEL_SIZE: u32 = 8192;

/// The most rules one stylesheet holds, counting rules nested in `@media`
/// and rules left out as invalid, and a `@starting-style` in a style rule
/// as two per selector of the rule: the rest of the sheet is left out.
pub const MAX_RULES: usize = 1 << 16;

/// Rules returned by one inspection, across all stylesheets.
pub const MAX_MATCHED_RULES: usize = 1024;

/// The deepest rules nest in `@media` and `@starting-style` blocks: a rule
/// inside one is at depth 1. A deeper block is left out.
pub const MAX_RULE_NESTING: usize = 16;

/// The most combinators one complex selector holds, such as the two of
/// `a > b c`: a selector with more is invalid.
pub const MAX_SELECTOR_COMBINATORS: usize = 64;

/// The most steps one match of a selector against an element takes; a match
/// that needs more fails. A step is a compound or simple selector tried on
/// an element, or a node passed while looking through siblings, children or
/// descendants.
pub const MAX_MATCH_STEPS: usize = 1 << 20;

/// The most stylesheets in a document's cascade once `@import`s are
/// expanded: further ones are left out.
pub const MAX_STYLESHEETS: usize = 256;

/// The most steps one styling of a document takes: a selector match counts
/// its steps (as [`MAX_MATCH_STEPS`] counts them), a rule that matches an
/// element one step per declaration, an element that declares custom
/// properties one step per property it inherits and per byte of the values
/// it declares, an element that declares a list of background layers, shadows
/// or transform functions or a gradient one step per byte of the list, and a
/// `var()` substitution one step per byte it reads and produces. Past it, the
/// remaining rules, custom properties and such lists are left out and the
/// remaining substitutions are invalid.
pub const MAX_STYLE_STEPS: usize = 1 << 25;

/// The longest length that a computed value keeps, in px, and the largest side
/// of an image in layout. Chromium's layout unit has the same range.
pub(crate) const MAX_LENGTH: f32 = 33_554_432.0;

/// The longest value, in bytes, that `var()` substitution may produce for
/// one property: a longer one is invalid at computed-value time.
pub const MAX_SUBSTITUTION_BYTES: usize = 1 << 16;

/// The deepest an element may sit and still generate a box, `<html>` at 1
/// (as [`MAX_DEPTH`] counts) and each `inline-block` or `inline-flex` box
/// around it in inline content counting as two levels: deeper elements get
/// none. Layout recurses once per level, twice through inline layout for
/// such a box, and this keeps it well within a 2 MiB stack in a debug build.
/// It also is the most clips that an item is in.
pub const MAX_BOX_DEPTH: usize = 64;

/// The most elements, text nodes and preserved tabs of one inline root that
/// get a style span of their own in parley, whose style table holds at most
/// 65,536 entries: the text of the rest takes the style around it, the rest
/// get no line boxes, and the tabs past it no tab stops.
pub const MAX_INLINE_SPANS: usize = 1 << 14;

/// The most boxes one layout of a document computes, counting a box once
/// for each time taffy computes it rather than taking it from its cache:
/// the remaining boxes get zero size.
pub const MAX_LAYOUT_STEPS: u64 = 1 << 22;

/// The most items one display list holds, an item that paints a gradient
/// counting once more for each of its colors, those that stand for its hints
/// included, and a transparent gradient once for each of its colors: what
/// would paint after them is left out.
pub const MAX_PAINT_ITEMS: usize = 1 << 18;

/// The most text that the pseudo-elements of one document generate, in
/// bytes: what comes after it in the order of the tree is left out.
pub const MAX_GENERATED_TEXT: usize = 4 << 20;

/// The most groups that one document fades as pictures of their own: each
/// element after them whose `opacity` fades several items has them fade one
/// by one.
pub const MAX_GROUPS: usize = 256;

/// The deepest that such groups nest: each deeper one has its items fade one
/// by one.
pub const MAX_GROUP_DEPTH: usize = 8;

/// The longest binding expression accepted, in bytes: a longer one does not
/// parse.
pub const MAX_EXPRESSION_BYTES: usize = 4096;

/// The deepest a binding expression nests: each operator, formatter, path
/// step, pair of parentheses or brackets and branch of `?:` around a part
/// counts one level, and an expression that nests deeper does not parse.
/// Evaluation recurses once per level.
pub const MAX_EXPRESSION_DEPTH: usize = 64;

/// The most arguments one formatter in a binding expression takes in
/// parentheses, not counting the value piped into it: a call with more does
/// not parse.
pub const MAX_FORMATTER_ARGUMENTS: usize = 8;

/// The longest text one binding produces, in bytes, and the longest string
/// that joining or a formatter makes while evaluating it: evaluating past
/// it fails.
pub const MAX_BOUND_TEXT_BYTES: usize = 1 << 16;

/// The most bindings one document holds: a text node or attribute with
/// `{{...}}` counts once, and so does each binding attribute. Those after
/// it in document order are left out, keeping their text as written.
pub const MAX_BINDINGS: usize = 1 << 14;

/// The most distinct source names the bindings of one document read: a
/// binding that reads one more is left out as [`MAX_BINDINGS`] says.
pub const MAX_SOURCES: usize = 256;

/// The most copies one `data-for` makes, one per list entry: the entries
/// after them get none, with one diagnostic. Generated nodes count toward
/// [`MAX_NODES`] like any other: a copy that would pass it is left out with
/// the ones after it, with one diagnostic. Entries also count toward
/// [`MAX_LOOP_ENTRIES`].
pub const MAX_LOOP_COPIES: usize = 1 << 12;

/// The most loop entries one document holds and evaluates at once, counting
/// every entry of every `data-for`, those `data-if` filters out included,
/// and one per `data-if` alone; a template's entries are taken in document
/// order, before those of the templates inside its copies. The entries past
/// it are left out, with one diagnostic, as if their lists ended there.
pub const MAX_LOOP_ENTRIES: usize = MAX_NODES;

/// The most bytes, estimated, that one document keeps in copies of loop
/// entries, which tell whether an entry changed. Entries past it keep none
/// and count as changed whenever their list is evaluated again.
pub const MAX_SNAPSHOT_BYTES: usize = 1 << 24;

/// The most reflected values a loop entry may hold and still be copied to
/// tell whether it changed; only entries made of numbers, `bool`, `char`,
/// text types, and structs, tuples, enums, lists, arrays and maps of them
/// are. Any other entry keeps no copy and counts as changed whenever its
/// list is evaluated again.
pub const MAX_SNAPSHOT_VALUES: usize = 256;

/// The most arguments one markup action (`data-on-<event>`) takes: an
/// action with more does not parse.
pub const MAX_ACTION_ARGUMENTS: usize = 16;

/// The most events one input queues; the rest are left out. Bubbling paths
/// are bounded by [`MAX_DEPTH`].
pub const MAX_INPUT_EVENTS: usize = 4 * MAX_DEPTH + 16;

/// The most events, and the most actions, that a document holds until its
/// owner takes them: further ones are left out, with one diagnostic.
pub const MAX_QUEUED_EVENTS: usize = 1 << 14;

/// The most bytes of a text field's value that typing and pasting reach:
/// text that would pass it is cut there, with one diagnostic.
pub const MAX_FIELD_VALUE: usize = 1 << 16;

/// The most undo steps a text field keeps: an edit past it drops the
/// oldest, with one diagnostic per field until its history is cleared.
pub const MAX_UNDO_STEPS: usize = 100;

/// The most bytes of clipboard text a paste takes in: the rest is left
/// out, with one diagnostic.
pub const MAX_CLIPBOARD_TEXT: usize = MAX_FIELD_VALUE;
