# Documents

A **document** is one HTML file with its stylesheets. Spawn an entity with a `UiDocument` to show it.

```rust
use bevy::prelude::*;
use bevy_html_ui::UiDocument;

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(UiDocument::new(assets.load("ui/hud.html")));

    // A pause menu above the HUD, hidden at first.
    commands.spawn(UiDocument {
        order: 1,
        visible: false,
        ..UiDocument::new(assets.load("ui/pause.html"))
    });
}
```

| Field | Meaning |
| --- | --- |
| `source` | The HTML file |
| `order` | Higher is on top. With equal orders, the later spawn is on top. |
| `visible` | Whether it is drawn. A hidden document stays up to date. |
| `scale` | Physical pixels per CSS pixel. `None` follows the window's scale factor, and is 1 for a world panel. |
| `size` | `None` for a screen document, or the texels of a [world panel](world-panels.md) |

A screen document covers the primary window and follows its size. It needs an active camera that targets that window.

## Changing a document

Each `UiDocument` gets its own `UiInstance`, which dereferences to a `Document`. Read its tree with `dom()` and change it with `dom_mut()`.

Files load in the background, so wait for the `UiDocumentReady` message before you touch the tree.

```rust
use bevy::prelude::*;
use bevy_html_ui::{UiDocumentReady, UiInstance};

fn greet(mut ready: MessageReader<UiDocumentReady>, mut instances: Query<&mut UiInstance>) {
    for message in ready.read() {
        let Ok(mut ui) = instances.get_mut(message.entity) else { continue };
        if let Some(title) = ui.dom().element_by_id("title") {
            ui.dom_mut().set_text_content(title, "Welcome back").unwrap();
        }
    }
}
```

For values that change often, use [bindings](bindings.md) instead of code like this.

- `element_by_id` walks the tree. Keep the `NodeId` it returns if you need it every frame.
- An id belongs to one tree. Removing a node makes its id invalid for good.
- The [`Dom` reference](../reference/dom.md) lists all methods.

## Reading back

After an update, a `Document` tells what it computed. Positions are CSS pixels from the document's origin.

| Method | Gives |
| --- | --- |
| `style(node)` | The computed style, one field per property. Rarely used properties are in its `rare` field. |
| `pseudo_style(node, pseudo)` | The same for `::before`, `::after` and scrollbar parts |
| `border_box(node)` | The border box, without transforms |
| `text_fragments(node)` | The line boxes of a text node, without transforms |
| `content_size()` | The size of the whole content |
| `elements_at(x, y)` | The elements under a point, topmost first, like `elementsFromPoint`. Follows transforms and skips `pointer-events: none`. |
| `hit_test(x, y)` | The first of them |
| `cursor_at(x, y)` | The `cursor` of that element |

Hit testing an unchanged document takes well under a microsecond.

## What happens when

- **Ready.** `UiDocumentReady` arrives once the HTML and all linked and imported sheets have loaded or failed, and the bindings have run. A sheet that failed counts as empty.
- **First picture.** Drawing also waits until the images have loaded or failed.
- **Every frame.** Changes from `Update` and `PostUpdate` show in the same frame. The work happens in `HtmlUiSystems::Update`, which runs in `Last`.
- **Drawing.** The UI is blended over the whole primary window after all cameras and tonemapping. That includes split viewports, `bevy_ui` and window screenshots. Colors blend in sRGB, as in a browser.
- **Idle.** An unchanged document keeps its texture, and only the last blend runs. An app in reactive mode wakes up for animations, carets and input.

## Paths and reloading

URLs are relative to the file that contains them. They load from Bevy's default asset source, even if the document itself came from another source such as `embedded://`. Import cycles are cut and reported.

Bevy's `file_watcher` feature reloads files while the game runs:

- **HTML:** the document is built again, manual changes are lost, ids change, and `UiDocumentReady` arrives again.
- **CSS:** the tree stays as it is.
- **Images, fonts and translations** reload too.

The old picture stays until the new one can be drawn.

## Troubleshooting

- `HtmlUiPlugin` does nothing but log a warning if Bevy's asset or render plugin is missing. Add it after `DefaultPlugins`.
- Problems in a file are logged with file, line and column.
- See [Debugging](debugging.md) to inspect a document in the running game.
