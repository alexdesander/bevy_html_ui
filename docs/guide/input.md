# Input

The plugin feeds mouse, touch, keyboard and IME input of the primary window to the documents. You react to it in one of two ways:

- **Actions** are named in the markup. Use them for buttons and menus.
- **Events** are everything that happens in a document. Use them when you need details.

## Actions

Name an action in the markup with `data-on-<event>`. It can carry arguments.

```html
<button data-on-click="settings">Settings</button>
<button data-for="moon : moons" data-on-click="plot(moon.name)">{{moon.name}}</button>
```

Read it as a `UiAction` message in `Update`.

```rust
use bevy::prelude::*;
use bevy_html_ui::{OwnedValue, UiAction};

fn act(mut actions: MessageReader<UiAction>) {
    for UiAction { action, .. } in actions.read() {
        match (action.name.as_str(), action.args.as_slice()) {
            ("settings", []) => info!("open the settings"),
            ("plot", [OwnedValue::String(moon)]) => info!("course to {moon}"),
            _ => {}
        }
    }
}
```

- Arguments are [expressions](bindings.md#expressions). They can use loop names, and `value` and `checked` of the control that sent the event. An argument that fails is null.
- An event bubbles from its target up to `<body>`, and each element with `data-on-<event>` sends its action. `data-stop-<event>` ends this.
- `focus`, `blur`, `pointerenter`, `pointerleave` and `scroll` do not bubble: only the target sends actions for them. Use `focusin` and `focusout` to catch focus from outside.
- A disabled element sends no actions.

## Events

`UiEvent` messages carry every event with its target. The names are those of the browser.

| Group | Events |
| --- | --- |
| Pointer | `pointerdown`, `pointerup`, `pointermove`, `pointerover`, `pointerout`, `pointerenter`, `pointerleave`, `click`, `dblclick`, `wheel` |
| Keyboard and focus | `keydown`, `keyup`, `focus`, `blur`, `focusin`, `focusout`, `cancel` |
| Form controls | `input`, `change` |
| Composition | `compositionstart`, `compositionupdate`, `compositionend` |
| Scrolling | `scroll` |
| Animation | `transitionrun`, `transitionstart`, `transitionend`, `transitioncancel`, `animationstart`, `animationiteration`, `animationend`, `animationcancel` |

`cancel` is sent by Escape or by `Nav::Cancel`. Events caused by input arrive in the same frame's `Update`. Events caused by changes from Rust or by an update, such as `scroll`, arrive in the next frame.

## Sharing input with the game

Raw Bevy input is always available. Ask whether the UI is using it before you react.

```rust
use bevy::prelude::*;
use bevy_html_ui::{ui_has_keyboard, ui_has_pointer};

fn shoot() {}
fn walk() {}

fn controls(app: &mut App) {
    app.add_systems(Update, (
        shoot.run_if(not(ui_has_pointer())),
        walk.run_if(not(ui_has_keyboard())),
    ));
}
```

The same information is in the `UiCapture` resource.

**The pointer** belongs to the UI while it is over an element, and during a press until its release. The bare `html` and `body` let it through, unless the viewport scrolls.

A transparent wrapper over the whole screen takes the pointer too. Let it through in CSS:

```css
.hud { pointer-events: none }
.hud button { pointer-events: auto }
```

**The keyboard** belongs to the UI while an element has focus in the document with key focus. A document gets key focus when it is pressed, or from `UiKeyFocus::set`. While no document has it, it also goes to one in which an element gets focus, for example by `autofocus`. It loses it with `UiKeyFocus::clear`, or with a press that no document takes.

**The cursor** follows the CSS `cursor` over the UI. Elsewhere it is `UiCursor.fallback`, which takes system icons only. The plugin replaces a custom window cursor at startup and after hover.

**Bevy's picking** is blocked behind the UI with the cargo feature `picking`. If the pointer moves to another entity, presses and releases within one frame, Bevy reports the press on the new entity and the release on the old one, so neither gets a click.

## Keyboard and gamepad navigation

| Key | Action |
| --- | --- |
| Tab, Shift+Tab | `Nav::Next`, `Nav::Previous`: through the focus order |
| Arrows | `Nav::Up`, `Down`, `Left`, `Right`: to the nearest element in that direction |
| Enter, Space | `Nav::ActivatePress`, then `Nav::ActivateRelease`: clicks the focused element |
| Escape | `Nav::Cancel`: sends `cancel` |

Send the same actions from a gamepad with `UiNavigate`, in the set `HtmlUiSystems::Inject`. They go to the document with key focus.

```rust
use bevy::prelude::*;
use bevy_html_ui::{HtmlUiSystems, Nav, UiNavigate};

fn navigate(pads: Query<&Gamepad>, mut navigation: MessageWriter<UiNavigate>) {
    for pad in &pads {
        if pad.just_pressed(GamepadButton::DPadDown) {
            navigation.write(UiNavigate(Nav::Down));
        }
        if pad.just_pressed(GamepadButton::South) {
            navigation.write(UiNavigate(Nav::ActivatePress));
        }
        if pad.just_released(GamepadButton::South) {
            navigation.write(UiNavigate(Nav::ActivateRelease));
        }
    }
}

fn add_gamepad(app: &mut App) {
    app.add_systems(PreUpdate, navigate.in_set(HtmlUiSystems::Inject));
}
```

To map the keys yourself, set `keyboard_navigation: false` on `HtmlUiPlugin`.

Links with `href`, buttons, form controls and elements with a `tabindex` can have focus, unless they are hidden or disabled.

## Injecting input

`UiInject` sends pointer, wheel, key or navigation input to one document, for a virtual cursor or a test. Send it in `HtmlUiSystems::Inject`.

- Positions are CSS pixels from the document's top left.
- `UiWheel::Pixels` takes CSS pixels, `UiWheel::Lines` takes lines of 40. Positive scrolls right and down.
- Injected input leaves the window's focus, capture and cursor alone.

In a frame, the window's input comes first in its own order, then `UiNavigate`, then `UiInject`.

## Touch

The first finger is the pointer. The other fingers stay available to the game.

- **In a scroll container**, the press waits. Lifting within 8 CSS pixels taps. Moving farther scrolls the innermost container that can move that way, without momentum.
- **Anywhere else** the press is immediate, also on a range, a scrollbar and the focused text field.
- Lifting the finger ends hover. A canceled touch sends no click.
- Tapping a text field asks for the phone's keyboard when the finger lifts.

## Clipboard and IME

The default feature `system_clipboard` uses the clipboard of Linux and Windows. On Wayland it needs Bevy's `wayland` feature. The primary selection of X11 is not supported.

To keep the clipboard inside the game, disable the default features, enable only `plugin`, and leave Bevy's own `system_clipboard` feature off. For a clipboard of your own, insert `UiClipboard::new(clipboard)`.

While a text field is edited, the plugin sets `ime_enabled` and `ime_position` of the primary window, and restores them afterward. Bevy passes a position only. It has no caret rectangle, no input purpose and no event for deleting surrounding text.

In a browser, both work differently: see [Running in a browser](browser.md#text-input).
