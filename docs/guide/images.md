# Images

Use a PNG file, or a texture that the game draws.

```html
<img src="planet.png" alt="A planet with a ring">
<div style="background: url(sky.png) center / cover"></div>
<img src="texture:map" alt="The minimap">
```

Image files are PNG only. Their paths are relative to the file that names them. One pixel of the image is one CSS pixel, unless CSS sizes it. Smaller sizes use mip levels. `image-rendering: pixelated` keeps hard edges.

## Textures of the game

Register a Bevy image under a name, and use it as `texture:<name>` in `src` or `url()`.

```rust
use bevy::prelude::*;
use bevy_html_ui::{UiTexture, UiTextures};

fn register(map: Handle<Image>, textures: &mut UiTextures) {
    textures.set("map", UiTexture::new(map));
}
```

The image must be a 2D color texture that can be filtered, with one sample per pixel. The [hud example](../../examples/hud.rs) draws a minimap with a second camera.

| Field of `UiTexture` | Default |
| --- | --- |
| `premultiplied` | `true`: colors are multiplied by their alpha. Set `false` for ordinary images such as a loaded PNG. |
| `encoding` | `Auto`: sRGB and floating-point formats are read as linear, others as sRGB-encoded |

**When does the UI see a change?**

- Changes through `Assets<Image>`, and active cameras that render into the image, are noticed.
- After a write by a render pass of your own, call `textures.mark_changed("map")`.
- `textures.remove("map")` unregisters the image.

A repeated texture wraps without a seam, also if a side is not a power of two.

## A picture that never appears

A document waits for its images before it is drawn first. If a `planet.png.meta` file names Bevy's own `ImageLoader`, the UI gets the wrong kind of asset and can wait forever. Delete the `.meta` file, or load the PNG as a Bevy image and register it as a texture.
