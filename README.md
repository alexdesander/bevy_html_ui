# bevy_html_ui

> **AI disclosure:** This crate, including its tests and docs, was largely developed by AI. It is carefully designed and very well tested, with more than 1,600 automated tests and pictures compared with Chromium's.

Write your game's UI in HTML and CSS, and bind it to Bevy resources and components.

![Items are dragged from a chest into a bag, with tooltips and stacks that merge](docs/images/inventory.gif)

```html
<div class="plate" data-show="enemy != null">
  <span>{{enemy.current | round}} / {{enemy.max}}</span>
  <button data-on-click="heal(10)">Heal</button>
</div>
```

- **HTML and CSS you know.** Blocks, flexbox, positioning, gradients, shadows, border images, transforms, transitions, keyframes, scrolling and form controls. Layout and styles are tested against recordings of Chromium.
- **Data bindings.** Any type that derives `Reflect` can fill texts, classes, styles, lists and form controls. Controls write back to it.
- **No scripts.** Markup sends named actions, and Rust handles them.
- **Screen and world.** Draw a document over the window or into a texture on a mesh.
- **Native and web.** Linux, Windows, WebGL2 and WebGPU, with keyboard, gamepad, touch and IME input.
- **Fast when idle.** An update does only the work that a change asks for. An unchanged document costs next to nothing.
- **Usable without Bevy's renderer.** The headless core takes HTML and CSS and gives a display list.

| | |
| --- | --- |
| [![A robot talks in a speech bubble, letter by letter, and the player picks a reply](docs/images/dialogue.gif)](examples/dialogue.rs) | [![A plate typed into a screen in the 3D world appears on a toy truck](docs/images/garage.gif)](examples/garage.rs) |
| **Dialogue:** every letter has its own CSS animation, and the bubbles follow the characters. | **Garage:** the screen and the plates of the truck are documents in the 3D world. |

[![A settings screen next to a running race](docs/images/settings.png)](examples/settings.rs)

**Settings:** the controls write into a resource by themselves. All of this runs in the [examples](#examples).

It is a strict subset of HTML and CSS, not a browser: there is no grid, no table and no float. See the [differences from Chromium](docs/reference/chromium-differences.md).

## Quick start

```toml
[dependencies]
bevy = "0.20"
bevy_html_ui = "0.1"
```

Write the document in `assets/hello.html`:

```html
<!DOCTYPE html>
<html><head><style>
@font-face { font-family: Voyage; src: url(AdwaitaSans-Regular.ttf) }
body { background: #19122b; color: #ffc680; font: 32px Voyage; padding: 48px }
</style></head><body>Welcome aboard!</body></html>
```

System fonts are never used, so put a font next to the document, such as [AdwaitaSans-Regular.ttf](examples/assets/ui/AdwaitaSans-Regular.ttf) ([license](examples/assets/ui/AdwaitaSans-LICENSE.txt)).

Then show it:

```rust,no_run
use bevy::prelude::*;
use bevy_html_ui::{HtmlUiPlugin, UiDocument};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(HtmlUiPlugin::default())
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.spawn(UiDocument::new(assets.load("hello.html")));
}
```

`cargo run` shows gold text on a dark background. **If you see nothing**, check the log: problems in HTML and CSS are reported with file, line and column. For the web, see [Running in a browser](docs/guide/browser.md).

## Examples

Clone the repository and run one with `cargo run --example inventory`. To try one in the browser, run `cargo run --release -p web-test -- serve inventory` and open `localhost:8080`.

| Example | Shows |
| --- | --- |
| [inventory](examples/inventory.rs) | Drag and drop between a chest, a bag and worn items, tooltips, pixel art with border images |
| [dialogue](examples/dialogue.rs) | Speech bubbles over 3D characters, text that appears by letter, replies by mouse or keys |
| [settings](examples/settings.rs) | Two-way bindings, binding keys, three languages from a translator, scaling the UI |
| [garage](examples/garage.rs) | A screen to click on in a 3D scene, and a document on a moving object |
| [menu](examples/menu.rs) | A title menu with pages that fade, by mouse or keyboard |
| [hud](examples/hud.rs) | Bars, cooldowns, labels at ships, and a minimap that a second camera draws |
| [world_panel](examples/world_panel.rs) | Two panels in a 3D scene that share a text field's value and a choice |

## Documentation

| Page | Read it to |
| --- | --- |
| [Documents](docs/guide/documents.md) | Show a document, change it from Rust, reload it |
| [Bindings](docs/guide/bindings.md) | Show game data in a document and write it back |
| [Input](docs/guide/input.md) | Handle clicks and events, share input with the game, use a gamepad |
| [Form controls](docs/guide/controls.md) | Use and style buttons, text fields, ranges and selects |
| [Scrolling](docs/guide/scrolling.md) | Scroll content and style scrollbars |
| [Images](docs/guide/images.md) | Show image files and textures of the game |
| [Animation](docs/guide/animation.md) | Run transitions and keyframes, pause them, slow them down |
| [Fonts and translation](docs/guide/fonts-and-translation.md) | Load fonts and offer several languages, with Fluent or a library of your choice |
| [World panels](docs/guide/world-panels.md) | Put a document on a mesh and point at it |
| [Running in a browser](docs/guide/browser.md) | Build for the web, and know its limits |
| [Debugging](docs/guide/debugging.md) | Inspect boxes, styles and rules |
| [Headless core](docs/guide/headless.md) | Use documents without a Bevy app |
| [Rendering](docs/guide/rendering.md) | Recover from lost devices, know the GPU's limits |

**Reference**, what is supported:

- [Elements and the HTML parser](docs/reference/html.md)
- [Selectors and at-rules](docs/reference/selectors.md)
- [CSS properties](docs/reference/properties.md)
- [`Dom` methods](docs/reference/dom.md)
- [Limits](docs/reference/limits.md)
- [Differences from Chromium](docs/reference/chromium-differences.md)

**Internals:** [architecture](docs/architecture.md), [performance and download size](docs/performance.md), [contributing](CONTRIBUTING.md), [changelog](CHANGELOG.md).

## Cargo features

| Feature | Default | Adds |
| --- | --- | --- |
| `plugin` | yes | The Bevy plugin and the renderer. Without it only the headless core remains. |
| `system_clipboard` | yes | The clipboard of Linux and Windows, through Bevy |
| `fluent` | no | [Translations](docs/guide/fonts-and-translation.md#translation) in [Fluent](https://projectfluent.org) files |
| `picking` | no | Blocks Bevy's picking behind the UI |
| `complex-scripts` | no | Line breaking by dictionary, for scripts without spaces between words |

The crate does not need `bevy_ui`. If you use both, documents are drawn above it.

## Status

| bevy_html_ui | Bevy |
| --- | --- |
| 0.1 | 0.20 |

Tested on Linux with Vulkan, and in Chromium with WebGL2, WebGPU and emulated touch. The Windows build is type-checked only. Physical phones, Safari, Firefox and a real native input method are untested. Right-to-left layout is not supported.

## License

MIT, see [LICENSE](LICENSE). Two parts come from other projects, also under the MIT license:

- `src/fluent_bundle` is a [modified](src/fluent_bundle/PATCH.md) copy of [fluent-bundle](https://github.com/projectfluent/fluent-rs), © 2017 Mozilla ([license](src/fluent_bundle/LICENSE-MIT)). Only the feature `fluent` compiles it.
- `src/render/shaders/slug.wgsl` derives from the [Slug](https://github.com/EricLengyel/Slug) reference shaders, © 2017 Eric Lengyel. The file has the license.

The 3D models of the examples are by [Kenney](https://kenney.nl) (CC0), and their fonts are under the OFL. See the [list of assets](examples/assets/README.md).
