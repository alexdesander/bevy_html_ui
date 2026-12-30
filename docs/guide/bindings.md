# Bindings

A binding shows a value of your game in a document and keeps it current.

```html
<p>Score: {{score.points}}</p>
<div class="bar" data-style-width="enemy.current / enemy.max * 100 + '%'"></div>
```

Give the document its data with `UiSources`, on the same entity. Each source has a name and is a resource, or a component of one entity.

```rust
use bevy::prelude::*;
use bevy_html_ui::{UiDocument, UiSources};

#[derive(Resource, Reflect)]
struct Score { points: u32 }

#[derive(Component, Reflect)]
struct Health { current: f32, max: f32, effects: Vec<String> }

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let enemy = commands.spawn(Health { current: 80.0, max: 100.0, effects: vec![] }).id();
    commands.spawn((
        UiDocument::new(assets.load("ui/hud.html")),
        UiSources::new()
            .resource::<Score>("score")
            .component::<Health>("enemy", enemy),
    ));
}
```

Bevy's change detection decides what is evaluated again. A source whose resource, entity or component does not exist reads as null.

## Markup

This nameplate shows most of what markup can do with the `enemy` from above.

```html
<div class="plate" data-class-low="enemy.current < enemy.max / 4" data-show="enemy != null">
<div class="bar" data-style-width="enemy.current / enemy.max * 100 + '%'"></div>
<span>{{enemy.current | round}} / {{enemy.max}}</span>
<span data-if="enemy.effects | len" class="effects">{{enemy.effects | len}} effects</span>
<ul><li data-for="effect, index : enemy.effects">{{index + 1}}. {{effect}}</li></ul>
</div>
```

| Markup | Does |
| --- | --- |
| `{{expression}}` | Shows the value in a text or an attribute. Write `{{'{{'}}` for a literal `{{`. |
| `data-class-<name>="expression"` | Adds the class while the value is truthy |
| `data-style-<property>="expression"` | Adds `property: value` to the `style` attribute. Null and false leave it out. |
| `data-attr-<name>="expression"` | Sets the attribute. Null and false remove it, true sets it empty. Wins over `{{...}}` in that attribute. |
| `data-show="expression"` | Hides the element with `display: none` while the value is falsy |
| `data-if="expression"` | Keeps the element in the tree only while the value is truthy |
| `data-for="item : list"` | Repeats the element for each entry of a list |
| `data-for="item, index : list"` | The same, with the entry's number from 0 |
| `data-value="path"` | Binds a control's value [both ways](#two-way-bindings) |
| `data-checked="path"` | Binds a checkbox or a radio [both ways](#two-way-bindings) |

Only `<body>` and its content bind, and only as written in the HTML file. Text that Rust sets later is never read as a binding.

### `data-show` or `data-if`?

`data-show` keeps the element, its ids and changes made from Rust. `data-if` removes the element with its subtree and later inserts a fresh copy with new ids. Prefer `data-show` for things that toggle often.

### Loops

- A list is a `Vec`, an array or a `Cow<'static, [T]>`.
- With `data-for` and `data-if` on one element, the loop comes first and `data-if` filters each copy.
- Copies are matched by position: existing ones are reused, missing ones are added at the end, and extra ones are removed from the end.
- Copies are ordinary elements. Selectors see them as if you had written them by hand.
- A copy whose entry did not change is not evaluated again, unless it reads another source that changed.

### Rules for changes from Rust

- A binding owns what it writes. It overwrites your change the next time its value changes.
- Moving or removing a bound node from Rust ends its bindings.
- A loop's copy that Rust moved or removed is made again at its place the next time its list is evaluated. If Rust removed the parent, the loop ends.

## Expressions

Expressions look like JavaScript.

| Operators, loosest first | Meaning |
| --- | --- |
| `value \| name`, `value \| name(arguments)` | Formatters, from left to right |
| `c ? a : b` | Choice |
| `\|\|`, `&&` | Or, and. They give a boolean. |
| `==`, `!=` | Same type and value |
| `<`, `<=`, `>`, `>=` | Compare numbers or strings |
| `+`, `-` | Add, subtract. `+` joins text if either side is a string. |
| `*`, `/`, `%` | Multiply, divide, remainder |
| `-`, `!` | Negate, not |
| `.field`, `[index]` | Look into structs, tuples (`.0`), enums, lists and maps |

- **Literals:** `12`, `0.5`, `1e3`, `'text'`, `"text"`, `true`, `false`, `null`.
- **Null is forgiving.** A field or an index of null is null, so `{{target.name}}` shows nothing without a target. An index past the end is null too.
- **Falsy** are `false`, null, 0, NaN, the empty string and an empty list. Everything else is truthy.
- **Numbers** show exactly if they are integers. Floats show as the shortest text that reads back as the same number.

The module documentation of `bevy_html_ui::bind` has the exact rules.

## Formatters

| Built in | Gives |
| --- | --- |
| `format(n)` | The number with `n` decimals |
| `round`, `floor`, `ceil`, `abs` | The rounded or absolute number |
| `min(x)`, `max(x)`, `clamp(low, high)` | The bounded number |
| `upper`, `lower` | The text in upper or lower case |
| `len` | The length of a text or a list |

Add your own to the `UiFormatters` resource. A formatter gets the piped value first, then the arguments in parentheses.

```rust
use bevy_html_ui::{Formatters, Value};

fn register(formatters: &mut Formatters) {
    // `{{enemy.current | percent(enemy.max)}}`
    formatters.insert("percent", |arguments: &[Value]| match arguments {
        [Value::Number(value), Value::Number(max)] => {
            Ok(Value::String(format!("{:.0} %", value.value() / max.value() * 100.0).into()))
        }
        _ => Err("takes two numbers".into()),
    });
}
```

In a Bevy system, call it as `register(&mut formatters.0)` with `mut formatters: ResMut<UiFormatters>`.

## Translated text

`t()` shows a message in the current language, with named arguments.

```html
<button title="{{ t('inventory.tip') }}">{{ t("inventory", count: player.items | len) }}</button>
```

- The id can be any string expression.
- Arguments are strings, numbers or booleans. Quote a name with a hyphen: `t("cart", "item-count": n)`.
- Numbers inside a Fluent message follow its language. A plain `{{n}}` does not.
- A language switch updates every binding that calls `t()`.
- Without a translator, `t()` is an error.
- `t()` works in every expression except the paths of `data-value` and `data-checked`.

[Fonts and translation](fonts-and-translation.md) explains where the texts come from.

## Two-way bindings

`data-value` and `data-checked` take a path instead of an expression. The control shows the value at the path and writes back on every `input` event.

```html
<label data-for="channel : settings.channels">
  {{channel.name}} <input type="range" data-value="channel.volume">
</label>
```

| Control | Attribute | The path holds |
| --- | --- | --- |
| Text or password field, textarea, range, select | `data-value` | The control's value |
| Checkbox | `data-checked` | A `bool` |
| Radio | `data-checked` | The `value` of the checked radio |

The plugin applies the writes before `Update`, and the source counts as changed. Without the plugin, see [Headless core](headless.md#two-way-bindings).

**Text fields bound to a number** never fight the person typing. Text that is no number yet, such as `1.` or `-`, is not written and not reported. While the field has focus, `1.50` stays `1.50` although the data holds 1.5.

**Radios:** bind every radio of a group to the same path and give each its own `value`. If several claim the group, the last one in the document wins.
