# `Dom` methods

A `Dom` is the tree of a document. Read it with `document.dom()` and change it with `document.dom_mut()`. A change shows after the next update.

An id that names no node of this tree is harmless: getters return nothing, and setters do nothing or return an error.

## Finding nodes

| `Dom` method | Does |
| --- | --- |
| `root()`, `document_element()`, `body()` | The document node, `<html>` and `<body>` |
| `element_by_id(id)` | The first element with that `id` |
| `query_selector(scope, &selectors)`, `query_selector_all` | The first element, or all elements, below `scope` that match, in tree order |
| `parent`, `first_child`, `last_child`, `next_sibling`, `previous_sibling`, `children`, `descendants` | Walk the tree. `descendants` is in tree order. |
| `kind(node)`, `tag(node)` | Whether it is the document, an element or a text, and its tag |
| `contains(node)` | Whether the id still names a node of this tree |

Selectors come from `css::SelectorList::parse(".item > span")`.

## Changing the tree

| `Dom` method | Does |
| --- | --- |
| `create_element(tag)`, `create_text(text)` | Makes a node outside the tree |
| `append_child(parent, child)`, `insert_before(parent, child, before)` | Puts a node into the tree, or moves it |
| `remove(node)` | Removes a node and everything below it. Their ids become invalid. |

## Text, attributes and classes

| `Dom` method | Does |
| --- | --- |
| `text`, `set_text` | The text of a text node |
| `text_content`, `set_text_content` | The text of a subtree. Setting it replaces all children with one text. Setting the same text again changes nothing. |
| `attribute`, `attributes`, `set_attribute`, `remove_attribute`, `id` | Attributes |
| `classes`, `has_class`, `add_class`, `remove_class`, `toggle_class(node, class, on)` | Classes |
| `set_style_property(node, property, value)`, `remove_style_property` | Declarations of the `style` attribute. An invalid value is an error. |

## Form controls

None of these sends an event. See [Form controls](../guide/controls.md).

| `Dom` method | Does |
| --- | --- |
| `control_kind(node)` | The kind of control, from the tag and the `type` |
| `value`, `set_value(node, value)` | The value, as HTML's `value` gives it |
| `checked`, `set_checked(node, on)` | Whether a checkbox or radio is checked. Checking a radio unchecks its group. |
| `indeterminate`, `set_indeterminate(node, on)` | Whether a control matches `:indeterminate`, and the flag of a checkbox |
| `selected_index`, `set_selected_index(node, index)` | The selected option of a select, or `None` |
| `selection_range(node)` | The selection of a text field in UTF-16 code units. If start and end are equal, it is the caret. |

## States

| `Dom` method | Does |
| --- | --- |
| `state`, `set_state(node, state, on)` | The flags that `:hover`, `:active` and the like match. Only `HOVER` and `ACTIVE` can be set. Focus changes with `Document::focus` and `Document::blur`, and the flags of form controls follow from their values: setting one of those does nothing, and panics in a debug build. |
